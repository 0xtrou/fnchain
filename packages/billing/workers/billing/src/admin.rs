//! Admin API for the Odoo app (`console-api.md` §7), read-only plus payment links.

use crate::store;
use crate::{odoo, provider, push};
use base64::Engine as _;
use serde::Deserialize;
use serde_json::{Value, json};
use snapfzz_billing_core::errors::{ADMIN_UNAUTHORIZED, UNKNOWN_PLAN};
use snapfzz_billing_core::paylink::{self, PayClaims};
use snapfzz_billing_core::quote::{Billing, quote_topup};
use snapfzz_shared_core::credits::Credits;
use snapfzz_shared_core::pricing::Pricing;
use snapfzz_shared_core::time::{parse_rfc3339, rfc3339};
use snapfzz_shared_core::{ApiError, ApiResult};
use snapfzz_shared_edge as edge;
use worker::{Env, Request};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::URL_SAFE_NO_PAD;
/// Payment links made for a person by staff last a week.
const ADMIN_LINK_TTL_MS: i64 = 7 * 24 * 60 * 60 * 1000;

pub fn require_admin(req: &Request, env: &Env) -> ApiResult<()> {
    let expected =
        edge::secret(env, "SNAPFZZ_ADMIN_TOKEN").map_err(|_| ApiError::of(&ADMIN_UNAUTHORIZED))?;
    let given = edge::bearer(req).unwrap_or_default();
    let same = !expected.is_empty()
        && given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |a, (x, y)| a | (x ^ y))
            == 0;
    if same {
        Ok(())
    } else {
        Err(ApiError::of(&ADMIN_UNAUTHORIZED))
    }
}

fn param(req: &Request, key: &str) -> Option<String> {
    req.url()
        .ok()?
        .query_pairs()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.to_string())
}

/// `GET /v1/admin/orders?updated_since&cursor&limit`.
pub async fn orders(req: &Request, env: &Env) -> ApiResult<Value> {
    require_admin(req, env)?;
    let limit = param(req, "limit")
        .and_then(|l| l.parse::<i64>().ok())
        .unwrap_or(200)
        .clamp(1, 500);
    let (mut since, mut after) = (0, String::new());
    if let Some(s) = param(req, "updated_since") {
        since = parse_rfc3339(&s)
            .ok_or_else(|| ApiError::invalid("updated_since", "Use an RFC 3339 time."))?;
    }
    if let Some(c) = param(req, "cursor") {
        let bad = || ApiError::invalid("cursor", "The cursor is not valid.");
        let raw = String::from_utf8(B64.decode(c).map_err(|_| bad())?).map_err(|_| bad())?;
        let (t, id) = raw.split_once(':').ok_or_else(bad)?;
        since = t.parse().map_err(|_| bad())?;
        after = id.to_string();
    }
    let db = push::db(env)?;
    let mut rows = store::orders_since(&db, since, &after, limit + 1).await?;
    let more = rows.len() as i64 > limit;
    rows.truncate(limit as usize);
    let next = if more {
        rows.last()
            .map(|o| B64.encode(format!("{}:{}", o.updated_at, o.id)))
    } else {
        None
    };
    Ok(
        json!({ "orders": rows.iter().map(odoo::admin_order).collect::<Vec<_>>(), "next_cursor": next }),
    )
}

#[derive(Deserialize)]
struct LinkInput {
    account_id: String,
    plan_id: Option<String>,
    billing: Option<Billing>,
    /// Whole credits or a credit string; carried as millicredits.
    credits: Option<Credits>,
}

/// `POST /v1/admin/payment-links`: a pay link for a plan or a top-up. The
/// checkout itself is created when the person opens the link.
pub async fn payment_link(req: &mut Request, env: &Env) -> ApiResult<Value> {
    require_admin(req, env)?;
    let input: LinkInput = edge::read_small_json(req).await?;
    // The account must exist.
    push::account_info(env, &input.account_id).await?;
    let p = Pricing::get();
    let now = edge::now_ms();
    let (kind, plan, billing, credits) = match (&input.plan_id, input.credits.map(Credits::mc)) {
        (Some(plan), None) => {
            p.plan(plan)
                .ok_or_else(|| ApiError::of(&UNKNOWN_PLAN).with_field("plan_id"))?;
            let b = input.billing.unwrap_or(Billing::Month);
            (
                "upgrade",
                Some(plan.clone()),
                Some(b.as_str().to_string()),
                None,
            )
        }
        (None, Some(c)) => {
            quote_topup(p, c)?;
            ("topup", None, None, Some(c))
        }
        _ => {
            return Err(ApiError::invalid(
                "plan_id",
                "Send plan_id (with billing) or credits.",
            ));
        }
    };
    let key = paylink::derive_key(&edge::secret(env, "INTERNAL_SECRET")?);
    let exp = now + ADMIN_LINK_TTL_MS;
    let token = paylink::sign(
        &key,
        &PayClaims {
            acc: input.account_id,
            kind: kind.into(),
            plan,
            billing,
            credits,
            exp,
            iat: now,
        },
    );
    Ok(
        json!({ "pay_url": format!("{}/pay/{token}", provider::web_origin(env)), "expires_at": rfc3339(exp) }),
    )
}
