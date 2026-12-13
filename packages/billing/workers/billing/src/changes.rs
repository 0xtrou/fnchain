//! D1 access for plan changes, Polar order ids and disputes
//! (`migrations/0111_plan_change.sql`). Rows in, rows out; no business rules.

use fnchain_shared_core::ApiResult;
use fnchain_shared_edge::d1;
use serde::Deserialize;
use worker::D1Database;

#[derive(Debug, Clone, Deserialize)]
pub struct ChangeRow {
    pub id: String,
    pub account_id: String,
    pub kind: String,
    pub status: String,
    pub from_plan: String,
    pub from_billing: String,
    pub to_plan: String,
    pub to_billing: String,
    pub provider: String,
    pub provider_sub: Option<String>,
    pub period_start: i64,
    pub period_end: i64,
    pub credit_start: i64,
    pub credit_end: i64,
    pub applies_at: Option<i64>,
    pub quoted_cents: Option<i64>,
    pub quoted_credits: Option<i64>,
    pub order_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

const COLUMNS: &str = "id, account_id, kind, status, from_plan, from_billing, to_plan, to_billing, provider, provider_sub, \
    period_start, period_end, credit_start, credit_end, applies_at, quoted_cents, quoted_credits, order_id, created_at, updated_at";

pub async fn insert(db: &D1Database, c: &ChangeRow) -> ApiResult<()> {
    d1::run(
        db,
        &format!(
            "INSERT INTO plan_change ({COLUMNS}) VALUES \
             (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)"
        ),
        &[
            (&c.id).into(),
            (&c.account_id).into(),
            (&c.kind).into(),
            (&c.status).into(),
            (&c.from_plan).into(),
            (&c.from_billing).into(),
            (&c.to_plan).into(),
            (&c.to_billing).into(),
            (&c.provider).into(),
            c.provider_sub.as_deref().into(),
            c.period_start.into(),
            c.period_end.into(),
            c.credit_start.into(),
            c.credit_end.into(),
            c.applies_at.into(),
            c.quoted_cents.into(),
            c.quoted_credits.into(),
            c.order_id.as_deref().into(),
            c.created_at.into(),
            c.updated_at.into(),
        ],
    )
    .await?;
    Ok(())
}

/// Move a change from status `from` to `to`. True when this call moved it.
pub async fn set_status(
    db: &D1Database,
    id: &str,
    from: &str,
    to: &str,
    now: i64,
) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "UPDATE plan_change SET status = ?3, updated_at = ?4 WHERE id = ?1 AND status = ?2",
        &[id.into(), from.into(), to.into(), now.into()],
    )
    .await?
        == 1)
}

pub async fn set_order(db: &D1Database, id: &str, order_id: &str, now: i64) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE plan_change SET order_id = ?2, updated_at = ?3 WHERE id = ?1",
        &[id.into(), order_id.into(), now.into()],
    )
    .await?;
    Ok(())
}

pub async fn set_applies_at(db: &D1Database, id: &str, at: i64, now: i64) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE plan_change SET applies_at = ?2, updated_at = ?3 WHERE id = ?1",
        &[id.into(), at.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// The account's newest change in `status`.
pub async fn latest(db: &D1Database, account: &str, status: &str) -> ApiResult<Option<ChangeRow>> {
    d1::first(
        db,
        &format!(
            "SELECT {COLUMNS} FROM plan_change WHERE account_id = ?1 AND status = ?2 \
             ORDER BY created_at DESC, id DESC LIMIT 1"
        ),
        &[account.into(), status.into()],
    )
    .await
}

pub async fn by_id(db: &D1Database, id: &str) -> ApiResult<Option<ChangeRow>> {
    d1::first(
        db,
        &format!("SELECT {COLUMNS} FROM plan_change WHERE id = ?1"),
        &[id.into()],
    )
    .await
}

/// Close every scheduled change of an account (a new change replaces it, as at Polar).
pub async fn close_scheduled(db: &D1Database, account: &str, to: &str, now: i64) -> ApiResult<()> {
    d1::run(
        db,
        "UPDATE plan_change SET status = ?2, updated_at = ?3 WHERE account_id = ?1 AND status = 'scheduled'",
        &[account.into(), to.into(), now.into()],
    )
    .await?;
    Ok(())
}

/// Remember which of our orders a Polar order paid. The first mapping wins.
pub async fn map_provider_order(
    db: &D1Database,
    provider_order: &str,
    order_id: &str,
    account: &str,
    now: i64,
) -> ApiResult<()> {
    d1::run(
        db,
        "INSERT OR IGNORE INTO provider_order (provider_order, order_id, account_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        &[provider_order.into(), order_id.into(), account.into(), now.into()],
    )
    .await?;
    Ok(())
}

pub async fn order_for_provider(
    db: &D1Database,
    provider_order: &str,
) -> ApiResult<Option<String>> {
    #[derive(Deserialize)]
    struct R {
        order_id: String,
    }
    let r: Option<R> = d1::first(
        db,
        "SELECT order_id FROM provider_order WHERE provider_order = ?1",
        &[provider_order.into()],
    )
    .await?;
    Ok(r.map(|r| r.order_id))
}

#[derive(Debug, Clone, Deserialize)]
pub struct DisputeRow {
    pub id: String,
    pub account_id: String,
    pub order_id: String,
    pub status: String,
    pub bucket: String,
    pub frozen: i64,
}

pub async fn dispute(db: &D1Database, id: &str) -> ApiResult<Option<DisputeRow>> {
    d1::first(
        db,
        "SELECT id, account_id, order_id, status, bucket, frozen FROM dispute WHERE id = ?1",
        &[id.into()],
    )
    .await
}

/// Record a new open dispute. False when it is already known.
pub async fn insert_dispute(db: &D1Database, d: &DisputeRow, now: i64) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "INSERT OR IGNORE INTO dispute (id, account_id, order_id, status, bucket, frozen, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        &[(&d.id).into(), (&d.account_id).into(), (&d.order_id).into(), (&d.status).into(), (&d.bucket).into(),
            d.frozen.into(), now.into()],
    )
    .await?
        == 1)
}

/// Close an open dispute. True when this call closed it.
pub async fn close_dispute(db: &D1Database, id: &str, status: &str, now: i64) -> ApiResult<bool> {
    Ok(d1::run(
        db,
        "UPDATE dispute SET status = ?2, updated_at = ?3 WHERE id = ?1 AND status = 'open'",
        &[id.into(), status.into(), now.into()],
    )
    .await?
        == 1)
}
