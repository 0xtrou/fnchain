//! `AccountDO`: one SQLite-backed Durable Object per `{account_id}:{mode}`.
//! It is the only writer of a balance (FR-CR-3) and implements the protocol of
//! `internal-contracts.md` §3. The logic is `fnchain_billing_core::account`; this
//! file loads and saves it and turns it into HTTP.
//!
//! Storage (DO SQLite):
//! - `account`: the balance, settings and free counters as one JSON row;
//! - `reservation`: one row per open reservation (the spend, to put it back);
//! - `grant_ref`: refs of grants already applied (idempotency);
//! - `usage_hour`: credits and calls per hour, flushed to the D1 ledger by the alarm;
//! - `jackpot_log`: this account's free jackpot spins (`do_account/jackpot.rs`, DEC-070).

use crate::DOMAIN;
use fnchain_billing_core::account::{
    Account, Grant, RateBucket, Reservation, ReserveError, ReserveRequest, day_of, ms_to_next_day,
    within_daily_limit,
};
use fnchain_billing_core::entitlements::Settings;
use fnchain_billing_core::errors::{DAILY_LIMIT_REACHED, INVALID_GRANT, RESERVATION_NOT_FOUND};
use fnchain_billing_core::paylink::{self, PayClaims};
use fnchain_billing_core::selection::{PaySuggestion, suggest};
use fnchain_billing_core::view::state_view;
use fnchain_billing_core::wallet::Bucket;
use fnchain_shared_core::catalog::Catalog;
use fnchain_shared_core::credits::credits_str;
use fnchain_shared_core::pricing::Pricing;
use fnchain_shared_core::{ApiError, ApiResult, codes};
use fnchain_shared_edge as edge;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::cell::RefCell;
use worker::{
    DurableObject, Env, Method, Request, Response, SqlStorage, SqlStorageValue, State,
    durable_object,
};

mod jackpot;

/// Usage rows are written to D1 this long after the last call.
const FLUSH_DELAY_MS: i64 = 10_000;

#[durable_object]
pub struct AccountDO {
    state: State,
    env: Env,
    bucket: RefCell<RateBucket>,
}

#[derive(Deserialize)]
struct JsonRow {
    json: String,
}

#[derive(Deserialize)]
struct UsageRow {
    hour: i64,
    credits: i64,
    calls: i64,
}

#[derive(Deserialize)]
struct NextRow {
    next: Option<i64>,
}

#[derive(Deserialize)]
struct Count {
    n: i64,
}

fn sql_err(e: worker::Error) -> ApiError {
    ApiError::internal(format!("do sql: {e}"))
}

impl AccountDO {
    fn sql(&self) -> SqlStorage {
        self.state.storage().sql()
    }

    fn rows<T: DeserializeOwned>(&self, q: &str, b: Vec<SqlStorageValue>) -> ApiResult<Vec<T>> {
        self.sql()
            .exec(q, b)
            .map_err(sql_err)?
            .to_array::<T>()
            .map_err(sql_err)
    }

    fn exec(&self, q: &str, b: Vec<SqlStorageValue>) -> ApiResult<()> {
        self.sql().exec(q, b).map_err(sql_err)?;
        Ok(())
    }

    fn init(&self) -> ApiResult<()> {
        for q in [
            "CREATE TABLE IF NOT EXISTS account (id INTEGER PRIMARY KEY CHECK (id = 1), json TEXT NOT NULL)",
            "CREATE TABLE IF NOT EXISTS reservation (id TEXT PRIMARY KEY, expires_at INTEGER NOT NULL, json TEXT NOT NULL)",
            "CREATE INDEX IF NOT EXISTS reservation_expires ON reservation(expires_at)",
            "CREATE TABLE IF NOT EXISTS grant_ref(ref TEXT PRIMARY KEY, at INTEGER NOT NULL)",
            "CREATE TABLE IF NOT EXISTS usage_hour (hour INTEGER PRIMARY KEY, credits INTEGER NOT NULL, calls INTEGER NOT NULL, \
             flushed_credits INTEGER NOT NULL DEFAULT 0, flushed_calls INTEGER NOT NULL DEFAULT 0)",
            "CREATE TABLE IF NOT EXISTS key_day (key_id TEXT NOT NULL, day INTEGER NOT NULL, credits INTEGER NOT NULL, \
             PRIMARY KEY (key_id, day))",
            "CREATE INDEX IF NOT EXISTS key_day_day ON key_day(day)",
            // Credits held per connection, so the daily limit sums an index range instead of
            // parsing every open reservation on every call.
            "CREATE TABLE IF NOT EXISTS reservation_hold (id TEXT PRIMARY KEY, key_id TEXT NOT NULL, credits INTEGER NOT NULL)",
            "CREATE INDEX IF NOT EXISTS reservation_hold_key ON reservation_hold(key_id, credits)",
            // Free jackpot spins of this account (DEC-070): `status` is pending or won.
            "CREATE TABLE IF NOT EXISTS jackpot_log (id TEXT PRIMARY KEY, key TEXT NOT NULL UNIQUE, at INTEGER NOT NULL, \
             status TEXT NOT NULL, json TEXT NOT NULL)",
            "CREATE INDEX IF NOT EXISTS jackpot_log_at ON jackpot_log(at)",
            "CREATE INDEX IF NOT EXISTS jackpot_log_status ON jackpot_log(status)",
        ] {
            self.exec(q, vec![])?;
        }
        Ok(())
    }

    /// `{account_id}` and `live` or `test`, from the object's name.
    fn identity(&self, req: Option<&Request>) -> (String, bool) {
        let name = self
            .state
            .id()
            .name()
            .or_else(|| req.and_then(|r| r.headers().get("X-Fnchain-Account").ok().flatten()))
            .unwrap_or_default();
        match name.rsplit_once(':') {
            Some((acc, mode)) => (acc.to_string(), mode == "test"),
            None => (name, false),
        }
    }

    fn load(&self, test: bool, now: i64) -> ApiResult<Account> {
        let p = Pricing::get();
        let rows: Vec<JsonRow> = self.rows("SELECT json FROM account WHERE id = 1", vec![])?;
        if let Some(r) = rows.first() {
            return serde_json::from_str(&r.json)
                .map_err(|e| ApiError::internal(format!("account state: {e}")));
        }
        Ok(if test {
            Account::new_test(p, now)
        } else {
            Account::new_live(p)
        })
    }

    fn save(&self, a: &Account) -> ApiResult<()> {
        let json = serde_json::to_string(a).map_err(|e| ApiError::internal(e.to_string()))?;
        self.exec(
            "INSERT INTO account (id, json) VALUES (1, ?) ON CONFLICT(id) DO UPDATE SET json = excluded.json",
            vec![json.into()],
        )
    }

    fn reservation(&self, id: &str) -> ApiResult<Option<Reservation>> {
        let rows: Vec<JsonRow> =
            self.rows("SELECT json FROM reservation WHERE id = ?", vec![id.into()])?;
        rows.first()
            .map(|r| serde_json::from_str(&r.json).map_err(|e| ApiError::internal(e.to_string())))
            .transpose()
    }

    fn open_reservations(&self) -> ApiResult<i64> {
        let n: Vec<Count> = self.rows("SELECT COUNT(*) AS n FROM reservation", vec![])?;
        Ok(n.first().map_or(0, |c| c.n))
    }

    /// Credits a connection has spent on a UTC day (committed calls).
    fn spent_on(&self, key_id: &str, day: i64) -> ApiResult<i64> {
        #[derive(Deserialize)]
        struct S {
            credits: i64,
        }
        let rows: Vec<S> = self.rows(
            "SELECT credits FROM key_day WHERE key_id = ? AND day = ?",
            vec![key_id.into(), day.into()],
        )?;
        Ok(rows.first().map_or(0, |r| r.credits))
    }

    /// Credits held by open reservations of a connection.
    fn held_by(&self, key_id: &str) -> ApiResult<i64> {
        let rows: Vec<Count> = self.rows(
            "SELECT COALESCE(SUM(credits), 0) AS n FROM reservation_hold WHERE key_id = ?",
            vec![key_id.into()],
        )?;
        Ok(rows.first().map_or(0, |r| r.n))
    }

    /// Remove an open reservation and its hold.
    fn drop_reservation(&self, id: &str) -> ApiResult<()> {
        self.exec("DELETE FROM reservation WHERE id = ?", vec![id.into()])?;
        self.exec("DELETE FROM reservation_hold WHERE id = ?", vec![id.into()])
    }

    /// Refuse a call that would take a connection past its daily limit.
    fn check_daily_limit(&self, input: &ReserveRequest, price: i64, now: i64) -> ApiResult<()> {
        let Some(limit) = input.daily_limit_credits else {
            return Ok(());
        };
        let spent = self.spent_on(&input.key_id, day_of(now))?;
        let held = self.held_by(&input.key_id)?;
        if within_daily_limit(limit, spent, held, price) {
            return Ok(());
        }
        let limit = credits_str(limit);
        Err(ApiError::new(
            &DAILY_LIMIT_REACHED,
            format!(
                "This connection reached its daily limit of {limit} credits. It resets at 00:00 UTC."
            ),
        )
        .with("daily_limit_credits", limit)
        .with("retry_after_s", (ms_to_next_day(now) + 999) / 1000))
    }

    /// Wake at `at` (Unix ms) unless an earlier alarm is already set.
    async fn wake_by(&self, at: i64) -> ApiResult<()> {
        let st = self.state.storage();
        let current = st.get_alarm().await.map_err(sql_err)?;
        if current.is_none_or(|c| c > at) {
            // An integer is an offset from now in milliseconds.
            st.set_alarm((at - edge::now_ms()).max(1))
                .await
                .map_err(sql_err)?;
        }
        Ok(())
    }

    fn pay_url(
        &self,
        acc: &str,
        a: &Account,
        required: i64,
        now: i64,
    ) -> ApiResult<Option<String>> {
        if a.test {
            return Ok(None);
        }
        let key = paylink::derive_key(&edge::secret(&self.env, "INTERNAL_SECRET")?);
        let p = Pricing::get();
        let (kind, plan, billing, credits) =
            match suggest(p, a.settings.plan_id.as_deref(), required) {
                PaySuggestion::Upgrade { plan_id } => {
                    ("upgrade", Some(plan_id), Some("month".to_string()), None)
                }
                PaySuggestion::Topup { credits } => ("topup", None, None, Some(credits)),
            };
        let token = paylink::sign(
            &key,
            &PayClaims {
                acc: acc.to_string(),
                kind: kind.into(),
                plan,
                billing,
                credits,
                exp: now + paylink::TTL_MS,
                iat: now,
            },
        );
        let web =
            edge::var(&self.env, "WEB_ORIGIN").unwrap_or_else(|| "http://127.0.0.1:3000".into());
        Ok(Some(format!("{}/pay/{token}", web.trim_end_matches('/'))))
    }

    fn tier_of(api_id: &str, version: u32) -> ApiResult<String> {
        let api = Catalog::get().api(api_id).ok_or_else(|| {
            ApiError::new(
                &codes::INVALID_INPUT,
                format!("{api_id} is not in the catalog."),
            )
            .with_field("api_id")
        })?;
        Ok(api
            .versions
            .iter()
            .find(|v| v.major == version)
            .map_or_else(|| api.credit_tier.clone(), |v| v.credit_tier.clone()))
    }

    async fn reserve(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        let input: ReserveRequest = edge::read_json(req).await?;
        let (acc, test) = self.identity(Some(req));
        let p = Pricing::get();
        let mut a = self.load(test, now)?;
        a.maintain(p, now);
        // A retry of the same request holds nothing twice.
        let id = fnchain_billing_core::account::reservation_id(&input.request_id);
        if let Some(r) = self.reservation(&id)? {
            return Ok(
                json!({ "reservation_id": r.id, "credits": r.credits, "remaining": a.remaining(now),
                "free_ref": r.free_ref, "priority": a.priority(p, now), "white_label": a.settings.white_label(p, now) }),
            );
        }
        if let Err(retry) = self.bucket.borrow_mut().take(a.settings.rps, now) {
            return Err(ApiError::new(
                &codes::RATE_LIMITED,
                format!("Over {} requests per second.", a.settings.rps),
            )
            .with("retry_after_s", retry));
        }
        let tier = Self::tier_of(&input.api_id, input.api_version)?;
        let held = if billing_enabled(&self.env) {
            a.reserve(p, &tier, &input, now)
        } else {
            Ok(a.reserve_unmetered(&input, now))
        };
        match held {
            Ok(r) => {
                // `a` is only a copy until saved, so a refusal here leaves no trace.
                self.check_daily_limit(&input, r.credits, now)?;
                let json =
                    serde_json::to_string(&r).map_err(|e| ApiError::internal(e.to_string()))?;
                self.exec(
                    "INSERT OR REPLACE INTO reservation (id, expires_at, json) VALUES (?, ?, ?)",
                    vec![r.id.clone().into(), r.expires_at.into(), json.into()],
                )?;
                if r.key_id.starts_with("agt_") {
                    self.exec(
                        "INSERT OR REPLACE INTO reservation_hold (id, key_id, credits) VALUES (?, ?, ?)",
                        vec![r.id.clone().into(), r.key_id.clone().into(), r.credits.into()],
                    )?;
                }
                self.save(&a)?;
                self.wake_by(r.expires_at).await?;
                Ok(
                    json!({ "reservation_id": r.id, "credits": r.credits, "remaining": a.remaining(now),
                    "free_ref": r.free_ref, "priority": a.priority(p, now), "white_label": a.settings.white_label(p, now) }),
                )
            }
            Err(ReserveError::ForbiddenTier { tier }) => Err(ApiError::new(
                &codes::FORBIDDEN_TIER,
                if test {
                    format!("Test keys cannot call {tier} APIs.")
                } else {
                    format!("This plan cannot call {tier} APIs. Upgrade to PRO or MAX.")
                },
            )
            .with("tier", tier)),
            Err(ReserveError::Insufficient {
                required,
                remaining,
            }) => {
                self.save(&a)?;
                let (need, left) = (credits_str(required), credits_str(remaining));
                let mut e = ApiError::new(
                    &codes::INSUFFICIENT_CREDITS,
                    format!("This call needs {need} credits; {left} remain."),
                )
                .with("credits_required", need)
                .with("credits_remaining", left);
                if let Some(url) = self.pay_url(&acc, &a, required, now)? {
                    e = e.with("pay_url", url);
                }
                Err(e)
            }
        }
    }

    async fn commit(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        #[derive(Deserialize)]
        struct Body {
            reservation_id: String,
            status: u16,
            #[serde(default)]
            #[allow(dead_code)]
            latency_ms: i64,
        }
        let b: Body = edge::read_json(req).await?;
        let (_, test) = self.identity(Some(req));
        let r = self
            .reservation(&b.reservation_id)?
            .ok_or_else(|| ApiError::of(&RESERVATION_NOT_FOUND))?;
        let mut a = self.load(test, now)?;
        let charged = a.commit(&r, b.status, now);
        self.drop_reservation(&b.reservation_id)?;
        if (200..300).contains(&b.status) {
            if charged > 0 && r.key_id.starts_with("agt_") {
                self.exec(
                    "INSERT INTO key_day (key_id, day, credits) VALUES (?, ?, ?) \
                     ON CONFLICT(key_id, day) DO UPDATE SET credits = credits + excluded.credits",
                    vec![r.key_id.clone().into(), day_of(now).into(), charged.into()],
                )?;
            }
            self.exec(
                "INSERT INTO usage_hour (hour, credits, calls) VALUES (?, ?, 1) \
                 ON CONFLICT(hour) DO UPDATE SET credits = credits + excluded.credits, calls = calls + 1",
                vec![(now / 3_600_000).into(), charged.into()],
            )?;
            self.wake_by(now + FLUSH_DELAY_MS).await?;
        }
        self.save(&a)?;
        Ok(json!({ "credits": charged, "remaining": a.remaining(now) }))
    }

    async fn release(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        #[derive(Deserialize)]
        struct Body {
            reservation_id: String,
        }
        let b: Body = edge::read_json(req).await?;
        let (_, test) = self.identity(Some(req));
        let mut a = self.load(test, now)?;
        if let Some(r) = self.reservation(&b.reservation_id)? {
            a.release(&r, now);
            self.drop_reservation(&b.reservation_id)?;
            self.save(&a)?;
        }
        Ok(json!({ "remaining": a.remaining(now) }))
    }

    /// Hold a reservation for longer. A job calls it before it runs: an unknown reservation
    /// (already released by the alarm) is `reservation_not_found`, and the job does not run.
    async fn extend(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        #[derive(Deserialize)]
        struct Body {
            reservation_id: String,
            hold_ms: i64,
        }
        let b: Body = edge::read_json(req).await?;
        let mut r = self
            .reservation(&b.reservation_id)?
            .ok_or_else(|| ApiError::of(&RESERVATION_NOT_FOUND))?;
        r.extend(now, b.hold_ms);
        let json = serde_json::to_string(&r).map_err(|e| ApiError::internal(e.to_string()))?;
        self.exec(
            "UPDATE reservation SET expires_at = ?, json = ? WHERE id = ?",
            vec![r.expires_at.into(), json.into(), r.id.clone().into()],
        )?;
        self.wake_by(r.expires_at).await?;
        Ok(json!({ "reservation_id": r.id, "expires_at": r.expires_at }))
    }

    async fn grant(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        let g: Grant = edge::read_json(req).await?;
        let (_, test) = self.identity(Some(req));
        self.apply_grant(g, test, now)
    }

    /// Apply a grant once per `ref`. No await between the ref check and the
    /// save, so two calls with the same ref cannot both apply it.
    fn apply_grant(&self, g: Grant, test: bool, now: i64) -> ApiResult<Value> {
        let bucket = Bucket::parse(&g.bucket)
            .ok_or_else(|| ApiError::of(&INVALID_GRANT).with_field("bucket"))?;
        if g.ref_.is_empty() || (g.delta == 0 && g.renew.is_none()) {
            return Err(ApiError::of(&INVALID_GRANT));
        }
        let mut a = self.load(test, now)?;
        let seen: Vec<Count> = self.rows(
            "SELECT COUNT(*) AS n FROM grant_ref WHERE ref = ?",
            vec![g.ref_.clone().into()],
        )?;
        if seen.first().is_some_and(|c| c.n > 0) {
            return Ok(
                json!({ "duplicate": true, "applied": 0, "remaining": a.remaining(now), "rolled_over": 0 }),
            );
        }
        let out = a.grant(&g, bucket, now);
        self.exec(
            "INSERT INTO grant_ref (ref, at) VALUES (?, ?)",
            vec![g.ref_.into(), now.into()],
        )?;
        self.save(&a)?;
        Ok(
            json!({ "duplicate": false, "applied": out.applied, "remaining": out.remaining,
            "rolled_over": out.rolled_over }),
        )
    }

    async fn settings(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        let s: Settings = edge::read_json(req).await?;
        let (_, test) = self.identity(Some(req));
        let mut a = self.load(test, now)?;
        a.apply_settings(s, now);
        self.save(&a)?;
        Ok(json!({ "ok": true }))
    }

    async fn state(&self, req: &Request, now: i64) -> ApiResult<Value> {
        let (_, test) = self.identity(Some(req));
        let mut a = self.load(test, now)?;
        a.maintain(Pricing::get(), now);
        self.save(&a)?;
        serde_json::to_value(state_view(&a, now, self.open_reservations()?))
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    async fn route(&self, req: &mut Request) -> ApiResult<Value> {
        let now = edge::now_ms();
        let path = req.path();
        let name = path.rsplit('/').next().unwrap_or("").to_string();
        match (req.method(), name.as_str()) {
            (Method::Post, "reserve") => self.reserve(req, now).await,
            (Method::Post, "commit") => self.commit(req, now).await,
            (Method::Post, "release") => self.release(req, now).await,
            (Method::Post, "extend") => self.extend(req, now).await,
            (Method::Post, "grant") => self.grant(req, now).await,
            (Method::Post, "settings") => self.settings(req, now).await,
            (Method::Get, "state") => self.state(req, now).await,
            (Method::Post, "jackpot-spin") => self.jackpot_spin(req, now).await,
            (Method::Get, "jackpot-state") => self.jackpot_state(req, now).await,
            _ => Err(ApiError::of(&codes::ROUTE_NOT_FOUND)),
        }
    }

    /// Put expired reservations back, then write usage hours to the D1 ledger.
    async fn tick(&self, now: i64) -> ApiResult<()> {
        let (acc, test) = self.identity(None);
        let expired: Vec<JsonRow> = self.rows(
            "SELECT json FROM reservation WHERE expires_at <= ?",
            vec![now.into()],
        )?;
        if !expired.is_empty() {
            let mut a = self.load(test, now)?;
            for row in &expired {
                if let Ok(r) = serde_json::from_str::<Reservation>(&row.json) {
                    a.release(&r, now);
                    self.drop_reservation(&r.id)?;
                    edge::log(
                        DOMAIN,
                        "reservation_expired",
                        json!({ "account_id": acc, "reservation": r.id }),
                    );
                }
            }
            self.save(&a)?;
        }
        let next: Vec<NextRow> =
            self.rows("SELECT MIN(expires_at) AS next FROM reservation", vec![])?;
        if let Some(at) = next.first().and_then(|n| n.next) {
            self.wake_by(at).await?;
        }
        if let Err(e) = self.flush_usage(&acc, test, now).await {
            edge::log(
                DOMAIN,
                "usage_flush_failed",
                json!({ "account_id": acc, "error": e.message }),
            );
            self.wake_by(now + 3 * FLUSH_DELAY_MS).await?;
        }
        Ok(())
    }

    /// One ledger row per account, mode and hour, with the hour's totals so far.
    async fn flush_usage(&self, acc: &str, test: bool, now: i64) -> ApiResult<()> {
        if acc.is_empty() {
            return Ok(());
        }
        let dirty: Vec<UsageRow> = self.rows(
            "SELECT hour, credits, calls FROM usage_hour WHERE credits != flushed_credits OR calls != flushed_calls",
            vec![],
        )?;
        if dirty.is_empty() {
            return Ok(());
        }
        let db = self
            .env
            .d1("CORE")
            .map_err(edge::internal("d1 binding CORE"))?;
        let mode = if test { "test" } else { "live" };
        for u in &dirty {
            let r = format!("usage:{acc}:{mode}:{}", u.hour);
            edge::d1::run(
                &db,
                "INSERT INTO credit_ledger (account_id, mode, delta, bucket, reason, calls, ref, created_at) \
                 VALUES (?1, ?2, ?3, NULL, 'usage', ?4, ?5, ?6) \
                 ON CONFLICT(account_id, ref) DO UPDATE SET delta = excluded.delta, calls = excluded.calls",
                &[acc.into(), mode.into(), (-u.credits).into(), u.calls.into(), (&r).into(), now.into()],
            )
            .await?;
            self.exec(
                "UPDATE usage_hour SET flushed_credits = ?, flushed_calls = ? WHERE hour = ?",
                vec![u.credits.into(), u.calls.into(), u.hour.into()],
            )?;
        }
        // Old hours are in the ledger; keep two days for the next write.
        self.exec(
            "DELETE FROM key_day WHERE day < ?",
            vec![(day_of(now) - 2).into()],
        )?;
        self.exec("DELETE FROM usage_hour WHERE hour < ? AND credits = flushed_credits AND calls = flushed_calls", vec![(now / 3_600_000 - 48).into()])?;
        Ok(())
    }
}

impl DurableObject for AccountDO {
    fn new(state: State, env: Env) -> Self {
        let this = AccountDO {
            state,
            env,
            bucket: RefCell::new(RateBucket::default()),
        };
        if let Err(e) = this.init() {
            worker::console_error!("account do init: {}", e.message);
        }
        this
    }

    async fn fetch(&self, mut req: Request) -> worker::Result<Response> {
        let rid = edge::request_id(&req);
        let r = self.route(&mut req).await;
        let (status, code) = match &r {
            Ok(_) => (200, None),
            Err(e) => (e.status(), Some(e.code())),
        };
        if status >= 500 {
            edge::log(
                DOMAIN,
                "do_error",
                json!({ "status": status, "code": code, "request_id": rid }),
            );
        }
        match r {
            Ok(v) => edge::json(200, &v, &rid),
            Err(e) => edge::error(&e, DOMAIN, &rid),
        }
    }

    async fn alarm(&self) -> worker::Result<Response> {
        if let Err(e) = self.tick(edge::now_ms()).await {
            worker::console_error!("account do alarm: {}", e.message);
        }
        Response::ok("ok")
    }
}

/// Whether calls are metered against credits. Off unless the deployment sets
/// `BILLING_ENABLED = "1"` (ADR-054): a self-hosted Fnchain is free and unmetered.
fn billing_enabled(env: &Env) -> bool {
    edge::var(env, "BILLING_ENABLED").is_some_and(|v| v == "1")
}
