//! Free jackpot spins in the AccountDO (DEC-070, ADR-046). The object runs one
//! account's spins in order: the limit check, the roll and the pending row are
//! written with no await in between, so two spins of one account cannot both
//! pass the check. The pot lives in D1 and is changed by one batch
//! (`fnchain_billing_core::jackpot::sql`); the win becomes a bonus grant whose
//! `ref` is the spin id, so a retry never grants twice.

use super::{AccountDO, Count, JsonRow};
use crate::DOMAIN;
use fnchain_billing_core::account::{DAY_MS, Grant, day_of};
use fnchain_billing_core::errors::{
    JACKPOT_CLOSED, JACKPOT_COOLDOWN, JACKPOT_DAILY_LIMIT, JACKPOT_IP_LIMIT, JACKPOT_POT_EMPTY,
    JACKPOT_WRONG_CHANNEL,
};
use fnchain_billing_core::jackpot::{Channel, Jackpot, Refusal, SpinOutcome, outcome, sql};
use fnchain_shared_core::credits::credits_str;
use fnchain_shared_core::time::rfc3339;
use fnchain_shared_core::{ApiError, ApiResult, ids};
use fnchain_shared_edge as edge;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use worker::{D1Database, Request};

/// The spin as the billing Worker asks for it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpinInput {
    /// Idempotency key: the same key returns the same spin.
    key: String,
    channel: Channel,
    #[serde(default)]
    connection_id: Option<String>,
    ip_hash: String,
    /// The masked email for the public list of wins.
    winner: String,
}

/// One spin of this account, kept in `jackpot_log.json`.
#[derive(Serialize, Deserialize, Clone)]
struct Spin {
    id: String,
    pot_id: String,
    channel: Channel,
    connection_id: Option<String>,
    prize: i64,
    awarded: i64,
    remaining: i64,
    ip_hash: String,
    winner: String,
    at: i64,
    expires_at: i64,
}

#[derive(Deserialize)]
struct OutcomeRow {
    remaining: i64,
    status: Option<String>,
    awarded: Option<i64>,
}

#[derive(Deserialize)]
struct AtRow {
    at: i64,
}

fn d1_err(e: worker::Error) -> ApiError {
    ApiError::internal(format!("d1: {e}"))
}

fn retry_s(next_at: i64, now: i64) -> i64 {
    ((next_at - now).max(0) + 999) / 1000
}

/// The error for a refused spin, with when the next one is allowed.
fn refused(r: Refusal, now: i64) -> ApiError {
    let (def, next_at, msg) = match r {
        Refusal::Cooldown { next_at } => (
            &JACKPOT_COOLDOWN,
            next_at,
            format!("Your next spin is at {}.", rfc3339(next_at)),
        ),
        Refusal::Daily { next_at } => (
            &JACKPOT_DAILY_LIMIT,
            next_at,
            format!(
                "No spins left today. Your next spin is at {}.",
                rfc3339(next_at)
            ),
        ),
    };
    ApiError::new(def, msg)
        .with("next_spin_at", rfc3339(next_at))
        .with("retry_after_s", retry_s(next_at, now))
}

impl AccountDO {
    fn d1(&self) -> ApiResult<D1Database> {
        self.env
            .d1("CORE")
            .map_err(edge::internal("d1 binding CORE"))
    }

    /// Times of the spins that count against the limits: won, and pending
    /// until they are settled. Older rows than two days are dropped.
    fn spin_times(&self, now: i64) -> ApiResult<Vec<i64>> {
        self.exec(
            "DELETE FROM jackpot_log WHERE at < ?",
            vec![(now - 2 * DAY_MS).into()],
        )?;
        let rows: Vec<AtRow> = self.rows(
            "SELECT at FROM jackpot_log WHERE at >= ?",
            vec![(now - 2 * DAY_MS).into()],
        )?;
        Ok(rows.into_iter().map(|r| r.at).collect())
    }

    fn log_entry(&self, key: &str) -> ApiResult<Option<(String, Spin)>> {
        #[derive(Deserialize)]
        struct Row {
            status: String,
            json: String,
        }
        let rows: Vec<Row> = self.rows(
            "SELECT status, json FROM jackpot_log WHERE key = ?",
            vec![key.into()],
        )?;
        rows.into_iter()
            .next()
            .map(|r| {
                serde_json::from_str::<Spin>(&r.json)
                    .map(|s| (r.status, s))
                    .map_err(|e| ApiError::internal(format!("jackpot log: {e}")))
            })
            .transpose()
    }

    /// Run the spin batch in D1. Safe to send again for the same spin.
    async fn take_from_pot(&self, s: &Spin, account: &str) -> ApiResult<SpinOutcome> {
        let j = Jackpot::get();
        let pot = j
            .pot(&s.pot_id)
            .ok_or_else(|| ApiError::internal("jackpot pot"))?;
        let key = j.pot_key(&pot.id);
        let db = self.d1()?;
        let now = edge::now_ms();
        let stmts = vec![
            edge::d1::stmt(
                &db,
                sql::SEED_POT,
                &[(&key).into(), pot.credits.mc().into(), now.into()],
            )?,
            edge::d1::stmt(
                &db,
                sql::CLAIM,
                &[
                    (&s.id).into(),
                    account.into(),
                    (&key).into(),
                    s.channel.as_str().into(),
                    s.connection_id.as_deref().into(),
                    s.prize.into(),
                    (&s.ip_hash).into(),
                    day_of(s.at).into(),
                    (&s.winner).into(),
                    s.at.into(),
                    s.expires_at.into(),
                    j.ip_daily_spins.into(),
                ],
            )?,
            edge::d1::stmt(
                &db,
                sql::TAKE,
                &[(&key).into(), s.prize.into(), (&s.id).into(), now.into()],
            )?,
            edge::d1::stmt(&db, sql::WIN, &[(&s.id).into(), (&key).into()])?,
            edge::d1::stmt(&db, sql::DROP, &[(&s.id).into()])?,
            edge::d1::stmt(&db, sql::OUTCOME, &[(&s.id).into(), (&key).into()])?,
        ];
        let results = db.batch(stmts).await.map_err(d1_err)?;
        let last = results
            .last()
            .ok_or_else(|| ApiError::internal("jackpot batch: no result"))?;
        let rows: Vec<OutcomeRow> = last.results().map_err(d1_err)?;
        let r = rows
            .into_iter()
            .next()
            .ok_or_else(|| ApiError::internal("jackpot batch: no pot"))?;
        Ok(outcome(r.remaining, r.status.as_deref(), r.awarded))
    }

    /// Credit a won spin: the D1 ledger row, then the bonus lot. Both are keyed
    /// on the spin id.
    async fn credit(&self, account: &str, s: &Spin, now: i64) -> ApiResult<()> {
        let db = self.d1()?;
        let ref_ = format!("jackpot:{}", s.id);
        edge::d1::run(
            &db,
            "INSERT OR IGNORE INTO credit_ledger (account_id, mode, delta, bucket, reason, calls, ref, created_at) \
             VALUES (?1, 'live', ?2, 'bonus', 'grant', 0, ?3, ?4)",
            &[account.into(), s.awarded.into(), (&ref_).into(), now.into()],
        )
        .await?;
        self.apply_grant(
            Grant {
                delta: s.awarded,
                bucket: "bonus".into(),
                reason: "jackpot".into(),
                ref_,
                expires_at: Some(s.expires_at),
                renew: None,
            },
            false,
            now,
        )?;
        if let Err(e) = edge::d1::run(&db, sql::GRANTED, &[(&s.id).into(), now.into()]).await {
            edge::log(
                DOMAIN,
                "jackpot_granted_mark_failed",
                json!({ "spin": s.id, "error": e.message }),
            );
        }
        Ok(())
    }

    /// Finish a spin whose D1 batch ran or may have run: credit a win, forget a
    /// spin that took nothing. Returns the outcome.
    async fn settle(&self, account: &str, mut s: Spin, now: i64) -> ApiResult<SpinOutcome> {
        let out = self.take_from_pot(&s, account).await?;
        match out {
            SpinOutcome::Won { awarded, remaining } => {
                s.awarded = awarded;
                s.remaining = remaining;
                self.credit(account, &s, now).await?;
                let json =
                    serde_json::to_string(&s).map_err(|e| ApiError::internal(e.to_string()))?;
                self.exec(
                    "UPDATE jackpot_log SET status = 'won', json = ? WHERE id = ?",
                    vec![json.into(), s.id.clone().into()],
                )?;
            }
            SpinOutcome::PotEmpty | SpinOutcome::IpLimit => {
                self.exec("DELETE FROM jackpot_log WHERE id = ?", vec![s.id.into()])?;
            }
        }
        Ok(out)
    }

    /// Spins left pending by an earlier failure: run their batch again.
    async fn settle_pending(&self, account: &str, now: i64) -> ApiResult<()> {
        let rows: Vec<JsonRow> = self.rows(
            "SELECT json FROM jackpot_log WHERE status = 'pending'",
            vec![],
        )?;
        for r in rows {
            let s: Spin =
                serde_json::from_str(&r.json).map_err(|e| ApiError::internal(e.to_string()))?;
            self.settle(account, s, now).await?;
        }
        Ok(())
    }

    fn spin_json(s: &Spin) -> Value {
        let j = Jackpot::get();
        let rarity = j
            .prizes
            .iter()
            .find(|p| p.credits.mc() == s.prize)
            .map(|p| p.rarity.clone());
        json!({
            "id": s.id, "pot": s.pot_id, "channel": s.channel,
            "prize": credits_str(s.prize), "credits": credits_str(s.awarded), "rarity": rarity,
            "created_at": rfc3339(s.at), "expires_at": rfc3339(s.expires_at),
            "pot_remaining": credits_str(s.remaining),
        })
    }

    fn you_json(&self, now: i64) -> ApiResult<Value> {
        let a = Jackpot::get().allowance(&self.spin_times(now)?, now);
        Ok(json!({
            "spins_left_today": a.spins_left_today,
            "next_spin_at": a.next_spin_at.map(rfc3339),
        }))
    }

    /// `POST /jackpot-spin` on `{account}:live`.
    pub(super) async fn jackpot_spin(&self, req: &mut Request, now: i64) -> ApiResult<Value> {
        let input: SpinInput = edge::read_json(req).await?;
        let (account, test) = self.identity(Some(req));
        if test || account.is_empty() {
            return Err(ApiError::new(
                &JACKPOT_WRONG_CHANNEL,
                "The jackpot gives live credits only.",
            ));
        }
        let j = Jackpot::get();
        if !j.open_at(now) {
            return Err(ApiError::of(&JACKPOT_CLOSED));
        }
        let pot = j
            .pot_for(input.channel)
            .ok_or_else(|| ApiError::of(&JACKPOT_WRONG_CHANNEL))?;
        // A retry with the same key gets the same spin.
        if let Some((status, s)) = self.log_entry(&input.key)? {
            if status == "won" {
                return Ok(
                    json!({ "spin": Self::spin_json(&s), "you": self.you_json(now)?, "replayed": true }),
                );
            }
            return self.finish(&account, s, now, true).await;
        }
        self.settle_pending(&account, now).await?;
        // From here to the insert there is no await: the check and the pending
        // row are one step for this account.
        let a = j.allowance(&self.spin_times(now)?, now);
        if let Some(r) = a.refusal {
            return Err(refused(r, now));
        }
        let roll = u64::from_be_bytes(edge::random::<8>()?);
        let prize = j.roll(roll).credits.mc();
        let s = Spin {
            id: ids::id("spin", &edge::random::<12>()?),
            pot_id: pot.id.clone(),
            channel: input.channel,
            connection_id: input.connection_id,
            prize,
            awarded: 0,
            remaining: 0,
            ip_hash: input.ip_hash,
            winner: input.winner,
            at: now,
            expires_at: now + j.expiry_ms(),
        };
        let json = serde_json::to_string(&s).map_err(|e| ApiError::internal(e.to_string()))?;
        self.exec(
            "INSERT INTO jackpot_log (id, key, at, status, json) VALUES (?, ?, ?, 'pending', ?)",
            vec![
                s.id.clone().into(),
                input.key.into(),
                now.into(),
                json.into(),
            ],
        )?;
        self.finish(&account, s, now, false).await
    }

    async fn finish(&self, account: &str, s: Spin, now: i64, replayed: bool) -> ApiResult<Value> {
        let id = s.id.clone();
        let mut won = s.clone();
        match self.settle(account, s, now).await {
            Ok(SpinOutcome::Won { awarded, remaining }) => {
                won.awarded = awarded;
                won.remaining = remaining;
                edge::log(
                    DOMAIN,
                    "jackpot_won",
                    json!({ "account_id": account, "spin": id, "pot": won.pot_id, "mc": awarded }),
                );
                Ok(
                    json!({ "spin": Self::spin_json(&won), "you": self.you_json(now)?, "replayed": replayed }),
                )
            }
            Ok(SpinOutcome::PotEmpty) => Err(ApiError::new(
                &JACKPOT_POT_EMPTY,
                "This pot is empty. Every credit in it has been won.",
            )
            .with("pot", won.pot_id)),
            Ok(SpinOutcome::IpLimit) => {
                let next = (day_of(now) + 1) * DAY_MS;
                Err(ApiError::of(&JACKPOT_IP_LIMIT)
                    .with("retry_after_s", retry_s(next, now))
                    .with("next_spin_at", rfc3339(next)))
            }
            // The batch may or may not have run: the spin stays pending and the
            // next call settles it.
            Err(e) => {
                edge::log(
                    DOMAIN,
                    "jackpot_settle_failed",
                    json!({ "account_id": account, "spin": id, "error": e.message }),
                );
                Err(e)
            }
        }
    }

    /// `GET /jackpot-state`: this account's limits.
    pub(super) async fn jackpot_state(&self, req: &Request, now: i64) -> ApiResult<Value> {
        let (account, test) = self.identity(Some(req));
        if !test && !account.is_empty() {
            self.settle_pending(&account, now).await?;
        }
        let pending: Vec<Count> = self.rows(
            "SELECT COUNT(*) AS n FROM jackpot_log WHERE status = 'pending'",
            vec![],
        )?;
        let mut you = self.you_json(now)?;
        you["pending"] = pending.first().map_or(0, |c| c.n).into();
        Ok(you)
    }
}
