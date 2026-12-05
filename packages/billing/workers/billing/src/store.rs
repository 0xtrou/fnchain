//! D1 access for the billing tables (`migrations/0100_billing.sql`). Rows in,
//! rows out; no business rules.

use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::entitlements::{FreeGrant, SubscriptionView, Trial};
use snapfzz_billing_core::gacha::DrawState;
use snapfzz_shared_core::ApiResult;
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::time::rfc3339;
use snapfzz_shared_edge::d1;
use worker::D1Database;

#[derive(Debug, Clone, Deserialize)]
pub struct SubRow {
    pub account_id: String,
    pub plan_id: String,
    pub billing: String,
    pub status: String,
    pub period_start: i64,
    pub period_end: i64,
    pub paid_until: i64,
    pub cancel_at_period_end: i64,
    pub cap_credits: Option<i64>,
    pub provider: Option<String>,
    pub provider_ref: Option<String>,
    pub promotion_id: Option<String>,
    pub promotion_months_left: Option<i64>,
    pub next_invoice_discount_bps: i64,
    pub upgrade_plan_id: Option<String>,
    pub upgrade_until: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

impl SubRow {
    pub fn view(&self) -> SubscriptionView {
        SubscriptionView {
            plan_id: self.plan_id.clone(),
            billing: self.billing.clone(),
            status: self.status.clone(),
            period_start: self.period_start,
            period_end: self.period_end,
            cap_credits: self.cap_credits,
            upgrade: self.upgrade_plan_id.clone().zip(self.upgrade_until),
        }
    }

    /// The console's `subscription`.
    pub fn json(&self) -> Value {
        json!({
            "plan_id": self.plan_id, "billing": self.billing, "status": self.status,
            "period_start": rfc3339(self.period_start), "period_end": rfc3339(self.period_end),
            "cancel_at_period_end": self.cancel_at_period_end != 0,
        })
    }
}

const SUB_COLUMNS: &str = "account_id, plan_id, billing, status, period_start, period_end, paid_until, cancel_at_period_end, \
    cap_credits, provider, provider_ref, promotion_id, promotion_months_left, next_invoice_discount_bps, \
    upgrade_plan_id, upgrade_until, created_at, updated_at";

pub async fn subscription(db: &D1Database, account: &str) -> ApiResult<Option<SubRow>> {
    d1::first(
        db,
        &format!("SELECT {SUB_COLUMNS} FROM subscription WHERE account_id = ?1"),
        &[account.into()],
    )
    .await
}

pub async fn subscription_by_provider(
    db: &D1Database,
    provider_ref: &str,
) -> ApiResult<Option<SubRow>> {
    d1::first(
        db,
        &format!("SELECT {SUB_COLUMNS} FROM subscription WHERE provider_ref = ?1"),
        &[provider_ref.into()],
    )
    .await
}

pub async fn save_subscription(db: &D1Database, s: &SubRow) -> ApiResult<()> {
    d1::run(
        db,
        &format!(
            "INSERT OR REPLACE INTO subscription ({SUB_COLUMNS}) VALUES \
             (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)"
        ),
        &[
            (&s.account_id).into(),
            (&s.plan_id).into(),
            (&s.billing).into(),
            (&s.status).into(),
            s.period_start.into(),
            s.period_end.into(),
            s.paid_until.into(),
            s.cancel_at_period_end.into(),
            s.cap_credits.into(),
            s.provider.as_deref().into(),
            s.provider_ref.as_deref().into(),
            s.promotion_id.as_deref().into(),
            s.promotion_months_left.into(),
            s.next_invoice_discount_bps.into(),
            s.upgrade_plan_id.as_deref().into(),
            s.upgrade_until.into(),
            s.created_at.into(),
            s.updated_at.into(),
        ],
    )
    .await?;
    Ok(())
}

/// The writes below change one thing each. A customer's own request (a cap, a
/// cancel, a draw reward) must never save a whole row read earlier: a webhook
/// (revoked, past due) may have changed `status` or `period_end` since, and the
/// stale row would put them back.
///
/// The spending cap, `None` for no cap.
pub async fn set_cap(
    db: &D1Database,
    account: &str,
    cap_credits: Option<i64>,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE subscription SET cap_credits = ?2, updated_at = ?3 WHERE account_id = ?1",
        &[account.into(), cap_credits.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Stop renewing at the end of the period (`1`) or keep renewing (`0`).
pub async fn set_cancel_at_period_end(
    db: &D1Database,
    account: &str,
    flag: i64,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE subscription SET cancel_at_period_end = ?2, updated_at = ?3 WHERE account_id = ?1",
        &[account.into(), flag.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// The plan a draw gave until `until`.
pub async fn set_upgrade(
    db: &D1Database,
    account: &str,
    plan_id: &str,
    until: i64,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE subscription SET upgrade_plan_id = ?2, upgrade_until = ?3, updated_at = ?4 WHERE account_id = ?1",
        &[account.into(), plan_id.into(), until.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Add a won next-invoice discount, in basis points, up to the whole invoice.
pub async fn add_invoice_discount(
    db: &D1Database,
    account: &str,
    bps: i64,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE subscription SET next_invoice_discount_bps = MIN(10000, next_invoice_discount_bps + ?2), updated_at = ?3 WHERE account_id = ?1",
        &[account.into(), bps.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Subscriptions whose credit period ended and that the monthly job can still
/// act on: a yearly plan to move into its next month, or a plan that is no
/// longer in force and has no `lapse` guard yet. Lapsed rows keep their old
/// `period_end` for good, so without this filter the oldest `limit` of them
/// would fill every run and starve the rest.
pub async fn due_subscriptions(db: &D1Database, now: i64, limit: i64) -> ApiResult<Vec<SubRow>> {
    d1::all(
        db,
        &format!(
            "SELECT {SUB_COLUMNS} FROM subscription WHERE period_end <= ?1 \
             AND ((status = 'active' AND billing = 'year' AND period_end < paid_until) \
                  OR status = 'canceled' OR (status = 'past_due' AND period_end <= ?3)) \
             AND NOT EXISTS (SELECT 1 FROM webhook_event w WHERE w.id = 'lapse:' || account_id || ':' || period_end) \
             ORDER BY period_end LIMIT ?2"
        ),
        &[
            now.into(),
            limit.into(),
            (now - snapfzz_billing_core::entitlements::GRACE_MS).into(),
        ],
    )
    .await
}

#[derive(Debug, Clone, Deserialize)]
pub struct OrderRow {
    pub id: String,
    pub account_id: String,
    pub kind: String,
    pub status: String,
    pub plan_id: Option<String>,
    pub billing: Option<String>,
    pub credits: Option<i64>,
    pub list_usd_cents: i64,
    pub discount_usd_cents: i64,
    pub total_usd_cents: i64,
    pub promotion_id: Option<String>,
    pub promotion_months: Option<i64>,
    pub next_invoice_discount_usd_cents: i64,
    pub provider: String,
    pub provider_ref: Option<String>,
    pub source: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub paid_at: Option<i64>,
}

impl OrderRow {
    /// The console's `Order`. `credits` is stored in millicredits and shown as
    /// a credit string.
    pub fn json(&self) -> Value {
        json!({
            "id": self.id, "kind": self.kind, "status": self.status, "plan_id": self.plan_id,
            "billing": self.billing, "credits": self.credits.map(credits_str), "total_usd_cents": self.total_usd_cents,
            "created_at": rfc3339(self.created_at),
        })
    }
}

const ORDER_COLUMNS: &str = "id, account_id, kind, status, plan_id, billing, credits, list_usd_cents, discount_usd_cents, \
    total_usd_cents, promotion_id, promotion_months, next_invoice_discount_usd_cents, provider, provider_ref, source, \
    created_at, updated_at, paid_at";

pub async fn insert_order(db: &D1Database, o: &OrderRow) -> ApiResult<()> {
    d1::run(
        db,
        &format!(
            "INSERT INTO billing_order ({ORDER_COLUMNS}) VALUES \
             (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19)"
        ),
        &[
            (&o.id).into(),
            (&o.account_id).into(),
            (&o.kind).into(),
            (&o.status).into(),
            o.plan_id.as_deref().into(),
            o.billing.as_deref().into(),
            o.credits.into(),
            o.list_usd_cents.into(),
            o.discount_usd_cents.into(),
            o.total_usd_cents.into(),
            o.promotion_id.as_deref().into(),
            o.promotion_months.into(),
            o.next_invoice_discount_usd_cents.into(),
            (&o.provider).into(),
            o.provider_ref.as_deref().into(),
            (&o.source).into(),
            o.created_at.into(),
            o.updated_at.into(),
            o.paid_at.into(),
        ],
    )
    .await?;
    Ok(())
}

pub async fn order(db: &D1Database, id: &str) -> ApiResult<Option<OrderRow>> {
    d1::first(
        db,
        &format!("SELECT {ORDER_COLUMNS} FROM billing_order WHERE id = ?1"),
        &[id.into()],
    )
    .await
}

pub async fn orders_for(db: &D1Database, account: &str) -> ApiResult<Vec<OrderRow>> {
    d1::all(
        db,
        &format!("SELECT {ORDER_COLUMNS} FROM billing_order WHERE account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 100"),
        &[account.into()],
    )
    .await
}

/// Orders changed after a cursor, oldest change first, for the admin API.
pub async fn orders_since(
    db: &D1Database,
    since: i64,
    after_id: &str,
    limit: i64,
) -> ApiResult<Vec<OrderRow>> {
    d1::all(
        db,
        &format!(
            "SELECT {ORDER_COLUMNS} FROM billing_order WHERE updated_at > ?1 OR (updated_at = ?1 AND id > ?2) \
             ORDER BY updated_at, id LIMIT ?3"
        ),
        &[since.into(), after_id.into(), limit.into()],
    )
    .await
}

pub async fn set_order_provider_ref(
    db: &D1Database,
    id: &str,
    provider_ref: &str,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE billing_order SET provider_ref = ?2, updated_at = ?3 WHERE id = ?1",
        &[id.into(), provider_ref.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// `pending` to `paid`. Only the caller that flips it goes on to fulfil the order.
pub async fn claim_order(db: &D1Database, id: &str, now: i64) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "UPDATE billing_order SET status = 'paid', paid_at = ?2, updated_at = ?2 WHERE id = ?1 AND status = 'pending'",
        &[id.into(), now.into()],
    )
    .await?
        == 1)
}

/// Put an order back to `pending` when fulfilment failed, so a retry can run it.
pub async fn reopen_order(db: &D1Database, id: &str, now: i64) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE billing_order SET status = 'pending', paid_at = NULL, updated_at = ?2 WHERE id = ?1 AND status = 'paid'",
        &[id.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// True the first time a key is seen. Guards steps that must not run twice.
pub async fn once(db: &D1Database, key: &str, now: i64) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "INSERT OR IGNORE INTO webhook_event (id, provider, type, received_at) VALUES (?1, 'internal', 'once', ?2)",
        &[key.into(), now.into()],
    )
    .await?
        == 1)
}

/// How long provider webhook ids are kept: far past any provider's retry window.
const WEBHOOK_RETENTION_MS: i64 = 30 * 86_400_000;
/// How long delivered Odoo events are kept, for tracing a delivery.
const OUTBOX_RETENTION_MS: i64 = 7 * 86_400_000;
const CLEANUP_BATCH: i64 = 500;
/// Two statements times twenty passes stays under the 50 queries a Workers Free invocation may run.
const CLEANUP_PASSES: usize = 20;

/// Delete webhook ids and delivered outbox rows past their retention, in
/// batches. Rows with provider `internal` are once-only guards (draw effects,
/// lapses) and stay: deleting one would let a retried step apply twice.
pub async fn cleanup(db: &D1Database, now: i64) -> ApiResult<Value> {
    let mut counts = serde_json::Map::new();
    for (name, sql, cutoff) in [
        (
            "webhook_event",
            "DELETE FROM webhook_event WHERE id IN (SELECT id FROM webhook_event WHERE provider <> 'internal' AND received_at < ?1 LIMIT 500)",
            now - WEBHOOK_RETENTION_MS,
        ),
        (
            "admin_outbox",
            "DELETE FROM admin_outbox WHERE id IN (SELECT id FROM admin_outbox WHERE delivered_at IS NOT NULL AND delivered_at < ?1 LIMIT 500)",
            now - OUTBOX_RETENTION_MS,
        ),
    ] {
        let mut total = 0;
        for _ in 0..CLEANUP_PASSES {
            let n = d1::run(db, sql, &[cutoff.into()]).await?;
            total += n;
            if n < CLEANUP_BATCH {
                break;
            }
        }
        counts.insert(name.into(), json!(total));
    }
    Ok(Value::Object(counts))
}

pub async fn seen_event(db: &D1Database, id: &str) -> ApiResult<bool> {
    #[derive(Deserialize)]
    struct N {
        n: i64,
    }
    let n: Option<N> = d1::first(
        db,
        "SELECT COUNT(*) AS n FROM webhook_event WHERE id = ?1",
        &[id.into()],
    )
    .await?;
    Ok(n.is_some_and(|n| n.n > 0))
}

pub async fn record_event(
    db: &D1Database,
    provider: &str,
    id: &str,
    ty: &str,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO webhook_event (id, provider, type, received_at) VALUES (?1, ?2, ?3, ?4)",
        &[id.into(), provider.into(), ty.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// One ledger row. Returns false when the ref was already there.
#[allow(clippy::too_many_arguments)]
pub async fn ledger(
    db: &D1Database,
    account: &str,
    mode: &str,
    delta: i64,
    bucket: Option<&str>,
    reason: &str,
    ref_: &str,
    now: i64,
) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "INSERT OR IGNORE INTO credit_ledger (account_id, mode, delta, bucket, reason, calls, ref, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6, ?7)",
        &[account.into(), mode.into(), delta.into(), bucket.into(), reason.into(), ref_.into(), now.into()],
    )
    .await?
        == 1)
}

/// Credits already taken back for refunds of an order (millicredits, positive).
pub async fn refunded_credits(db: &D1Database, account: &str, order_id: &str) -> ApiResult<i64> {
    #[derive(Deserialize)]
    struct N {
        n: i64,
    }
    let pattern = format!("refund:{order_id}:%");
    let n: Option<N> = d1::first(
        db,
        "SELECT COALESCE(-SUM(delta), 0) AS n FROM credit_ledger WHERE account_id = ?1 AND ref LIKE ?2",
        &[account.into(), (&pattern).into()],
    )
    .await?;
    Ok(n.map_or(0, |n| n.n))
}

pub async fn ledger_page(db: &D1Database, account: &str, limit: i64) -> ApiResult<Vec<Value>> {
    #[derive(Deserialize)]
    struct Row {
        delta: i64,
        bucket: Option<String>,
        reason: String,
        calls: i64,
        mode: String,
        ref_: String,
        created_at: i64,
    }
    let rows: Vec<Row> = d1::all(
        db,
        "SELECT delta, bucket, reason, calls, mode, ref AS ref_, created_at FROM credit_ledger WHERE account_id = ?1 \
         ORDER BY id DESC LIMIT ?2",
        &[account.into(), limit.into()],
    )
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            json!({ "delta": r.delta, "bucket": r.bucket, "reason": r.reason, "calls": r.calls, "mode": r.mode,
                "ref": r.ref_, "created_at": rfc3339(r.created_at) })
        })
        .collect())
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_invoice(
    db: &D1Database,
    id: &str,
    account: &str,
    order_id: Option<&str>,
    kind: &str,
    amount: i64,
    discount: i64,
    refund_due: i64,
    overage_credits: i64,
    status: &str,
    period: Option<(i64, i64)>,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO invoice (id, account_id, order_id, kind, amount_usd_cents, discount_usd_cents, \
         refund_due_usd_cents, overage_credits, status, period_start, period_end, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        &[
            id.into(),
            account.into(),
            order_id.into(),
            kind.into(),
            amount.into(),
            discount.into(),
            refund_due.into(),
            overage_credits.into(),
            status.into(),
            period.map(|p| p.0).into(),
            period.map(|p| p.1).into(),
            now.into(),
        ],
    )
    .await?;
    Ok(())
}

pub async fn invoices_for(db: &D1Database, account: &str) -> ApiResult<Vec<Value>> {
    #[derive(Deserialize)]
    struct Row {
        id: String,
        kind: String,
        amount_usd_cents: i64,
        discount_usd_cents: i64,
        refund_due_usd_cents: i64,
        overage_credits: i64,
        status: String,
        period_start: Option<i64>,
        period_end: Option<i64>,
        created_at: i64,
    }
    let rows: Vec<Row> = d1::all(
        db,
        "SELECT id, kind, amount_usd_cents, discount_usd_cents, refund_due_usd_cents, overage_credits, status, \
         period_start, period_end, created_at FROM invoice WHERE account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT 100",
        &[account.into()],
    )
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| {
            json!({ "id": r.id, "kind": r.kind, "amount_usd_cents": r.amount_usd_cents,
                "discount_usd_cents": r.discount_usd_cents, "refund_due_usd_cents": r.refund_due_usd_cents,
                "overage_credits": r.overage_credits, "status": r.status,
                "period_start": r.period_start.map(rfc3339), "period_end": r.period_end.map(rfc3339),
                "created_at": rfc3339(r.created_at) })
        })
        .collect())
}

#[derive(Debug, Clone, Default)]
pub struct BenefitState {
    pub selected: Vec<String>,
    pub changed_period: Option<i64>,
    pub extra_slots: i64,
}

pub async fn benefit_state(db: &D1Database, account: &str) -> ApiResult<BenefitState> {
    #[derive(Deserialize)]
    struct Row {
        selected: String,
        changed_period: Option<i64>,
        extra_slots: i64,
    }
    let r: Option<Row> = d1::first(
        db,
        "SELECT selected, changed_period, extra_slots FROM benefit_state WHERE account_id = ?1",
        &[account.into()],
    )
    .await?;
    Ok(r.map_or_else(BenefitState::default, |r| BenefitState {
        selected: serde_json::from_str(&r.selected).unwrap_or_default(),
        changed_period: r.changed_period,
        extra_slots: r.extra_slots,
    }))
}

pub async fn save_benefit_state(
    db: &D1Database,
    account: &str,
    s: &BenefitState,
    now: i64,
) -> ApiResult<()> {
    let selected = serde_json::to_string(&s.selected).unwrap_or_else(|_| "[]".into());
    d1::run(
        db,
        "INSERT OR REPLACE INTO benefit_state (account_id, selected, changed_period, extra_slots, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5)",
        &[account.into(), (&selected).into(), s.changed_period.into(), s.extra_slots.into(), now.into()],
    )
    .await?;
    Ok(())
}

pub async fn trials(db: &D1Database, account: &str, now: i64) -> ApiResult<Vec<Trial>> {
    #[derive(Deserialize)]
    struct Row {
        benefit_id: String,
        until: i64,
    }
    let rows: Vec<Row> = d1::all(
        db,
        "SELECT benefit_id, until FROM benefit_trial WHERE account_id = ?1 AND until > ?2 ORDER BY until",
        &[account.into(), now.into()],
    )
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| Trial {
            benefit: r.benefit_id,
            until: r.until,
        })
        .collect())
}

pub async fn insert_trial(
    db: &D1Database,
    id: &str,
    account: &str,
    benefit: &str,
    until: i64,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO benefit_trial (id, account_id, benefit_id, until, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        &[id.into(), account.into(), benefit.into(), until.into(), now.into()],
    )
    .await?;
    Ok(())
}

pub async fn free_grants(db: &D1Database, account: &str, now: i64) -> ApiResult<Vec<FreeGrant>> {
    #[derive(Deserialize)]
    struct Row {
        ref_: String,
        scope: String,
        calls: i64,
        until: Option<i64>,
    }
    let rows: Vec<Row> = d1::all(
        db,
        "SELECT ref AS ref_, scope, calls, until FROM free_grant WHERE account_id = ?1 AND (until IS NULL OR until > ?2)",
        &[account.into(), now.into()],
    )
    .await?;
    Ok(rows
        .into_iter()
        .map(|r| FreeGrant {
            ref_: r.ref_,
            scope: r.scope,
            calls: r.calls,
            until: r.until,
        })
        .collect())
}

pub async fn insert_free_grant(
    db: &D1Database,
    ref_: &str,
    account: &str,
    scope: &str,
    calls: i64,
    until: Option<i64>,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO free_grant (ref, account_id, scope, calls, until, created_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[ref_.into(), account.into(), scope.into(), calls.into(), until.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Draw counters and their version, for optimistic updates.
pub async fn draw_state(db: &D1Database, account: &str) -> ApiResult<(DrawState, i64)> {
    #[derive(Deserialize)]
    struct Row {
        pity: i64,
        pulls_carried: i64,
        pulls_current: i64,
        period_best: Option<i64>,
        version: i64,
    }
    let r: Option<Row> = d1::first(
        db,
        "SELECT pity, pulls_carried, pulls_current, period_best, version FROM draw_state WHERE account_id = ?1",
        &[account.into()],
    )
    .await?;
    Ok(r.map_or((DrawState::default(), 0), |r| {
        (
            DrawState {
                pity: r.pity,
                pulls_carried: r.pulls_carried,
                pulls_current: r.pulls_current,
                period_best: r.period_best.map(|b| b as usize),
            },
            r.version,
        )
    }))
}

pub async fn ensure_draw_state(db: &D1Database, account: &str, now: i64) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO draw_state (account_id, updated_at) VALUES (?1, ?2)",
        &[account.into(), now.into()],
    )
    .await?;
    Ok(())
}

pub struct DrawRow {
    pub id: String,
    pub period_start: Option<i64>,
    pub rarity: String,
    pub reward_id: String,
    pub pity_before: i64,
    pub pity_after: i64,
    pub guaranteed: bool,
}

/// Save new counters and the pulls made, in one transaction, only if nobody
/// else changed the counters since `version`. Returns whether this call won.
///
/// The pulls are inserted first, each only while the counters still have the
/// version this call read, and the counters are bumped last. A D1 batch is one
/// transaction, so a second call that read the same version finds the version
/// moved by then: it inserts no pull and its update matches no row. (With the
/// bump first, the loser's inserts would see the winner's new version and
/// pass, so one pull paid for several draws.)
pub async fn save_draws(
    db: &D1Database,
    account: &str,
    st: &DrawState,
    version: i64,
    pulls: &[DrawRow],
    now: i64,
) -> ApiResult<bool> {
    let best = st.period_best.map(|b| b as i64);
    let mut stmts = Vec::with_capacity(pulls.len() + 1);
    for p in pulls {
        stmts.push(d1::stmt(
            db,
            "INSERT INTO draw (id, account_id, period_start, rarity, reward_id, pity_before, pity_after, guaranteed, applied, created_at) \
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9 WHERE (SELECT version FROM draw_state WHERE account_id = ?2) = ?10",
            &[
                (&p.id).into(),
                account.into(),
                p.period_start.into(),
                (&p.rarity).into(),
                (&p.reward_id).into(),
                p.pity_before.into(),
                p.pity_after.into(),
                (p.guaranteed as i64).into(),
                now.into(),
                version.into(),
            ],
        )?);
    }
    stmts.push(d1::stmt(
        db,
        "UPDATE draw_state SET pity = ?2, pulls_carried = ?3, pulls_current = ?4, period_best = ?5, \
         version = version + 1, updated_at = ?6 WHERE account_id = ?1 AND version = ?7",
        &[
            account.into(),
            st.pity.into(),
            st.pulls_carried.into(),
            st.pulls_current.into(),
            best.into(),
            now.into(),
            version.into(),
        ],
    )?);
    d1::batch(db, stmts).await?;
    // The inserts are all or nothing, so the first pull says who won.
    Ok(match pulls.first() {
        Some(first) => draw_exists(db, &first.id).await?,
        None => false,
    })
}

async fn draw_exists(db: &D1Database, id: &str) -> ApiResult<bool> {
    #[derive(Deserialize)]
    struct N {
        n: i64,
    }
    let n: Option<N> = d1::first(
        db,
        "SELECT COUNT(*) AS n FROM draw WHERE id = ?1",
        &[id.into()],
    )
    .await?;
    Ok(n.is_some_and(|n| n.n > 0))
}

/// Overwrite the draw counters (a new period's grant).
pub async fn set_draw_state(
    db: &D1Database,
    account: &str,
    st: &DrawState,
    now: i64,
) -> ApiResult<()> {
    ensure_draw_state(db, account, now).await?;
    d1::run(
        db,
        "UPDATE draw_state SET pity = ?2, pulls_carried = ?3, pulls_current = ?4, period_best = ?5, \
         version = version + 1, updated_at = ?6 WHERE account_id = ?1",
        &[
            account.into(),
            st.pity.into(),
            st.pulls_carried.into(),
            st.pulls_current.into(),
            st.period_best.map(|b| b as i64).into(),
            now.into(),
        ],
    )
    .await?;
    Ok(())
}

#[derive(Debug, Clone, Deserialize)]
pub struct DrawRecord {
    pub id: String,
    pub rarity: String,
    pub reward_id: String,
    pub pity_before: i64,
    pub pity_after: i64,
    pub guaranteed: i64,
    pub created_at: i64,
}

pub async fn draws(db: &D1Database, account: &str, limit: i64) -> ApiResult<Vec<DrawRecord>> {
    d1::all(
        db,
        "SELECT id, rarity, reward_id, pity_before, pity_after, guaranteed, created_at FROM draw \
         WHERE account_id = ?1 ORDER BY created_at DESC, id DESC LIMIT ?2",
        &[account.into(), limit.into()],
    )
    .await
}

pub async fn unapplied_draws(db: &D1Database, account: &str) -> ApiResult<Vec<DrawRecord>> {
    d1::all(
        db,
        "SELECT id, rarity, reward_id, pity_before, pity_after, guaranteed, created_at FROM draw \
         WHERE account_id = ?1 AND applied = 0 ORDER BY created_at, id",
        &[account.into()],
    )
    .await
}

pub async fn mark_draw_applied(db: &D1Database, id: &str) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE draw SET applied = 1 WHERE id = ?1",
        &[id.into()],
    )
    .await?;
    Ok(())
}

/// Count and newest activity of an account's active keys, read-only from identity's table.
pub async fn key_stats(db: &D1Database, account: &str) -> (i64, Option<i64>) {
    #[derive(Deserialize)]
    struct Row {
        n: i64,
        last: Option<i64>,
    }
    let r: ApiResult<Option<Row>> = d1::first(
        db,
        "SELECT COUNT(*) AS n, MAX(last_used_at) AS last FROM api_key WHERE account_id = ?1 AND revoked_at IS NULL",
        &[account.into()],
    )
    .await;
    r.ok().flatten().map_or((0, None), |r| (r.n, r.last))
}
