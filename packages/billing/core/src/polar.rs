//! Polar webhooks: signature check (Standard Webhooks, with Polar's older
//! variant) and normalisation of the events billing acts on. The dev payment
//! provider sends the same events with the same signature, so one code path
//! serves both.

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use hmac::{Hmac, Mac};
use serde_json::Value;
use sha2::Sha256;

/// Deliveries older or newer than this many seconds are rejected.
pub const TOLERANCE_SECS: i64 = 300;

fn hmac_b64(key: &[u8], id: &str, ts: &str, body: &[u8]) -> Option<String> {
    let mut m = <Hmac<Sha256> as Mac>::new_from_slice(key).ok()?;
    m.update(id.as_bytes());
    m.update(b".");
    m.update(ts.as_bytes());
    m.update(b".");
    m.update(body);
    Some(B64.encode(m.finalize().into_bytes()))
}

/// Keys a secret may mean: the UTF-8 bytes of the whole string (Polar's
/// original scheme), or the base64 part after `whsec_` (Standard Webhooks).
fn keys(secret: &str) -> Vec<Vec<u8>> {
    let mut out = vec![secret.as_bytes().to_vec()];
    if let Some(rest) = secret.strip_prefix("whsec_")
        && let Ok(k) = B64.decode(rest)
    {
        out.push(k);
    }
    out
}

/// `v1,<base64 hmac>` for the headers of a delivery.
pub fn sign(secret: &str, id: &str, ts: &str, body: &[u8]) -> String {
    format!(
        "v1,{}",
        hmac_b64(secret.as_bytes(), id, ts, body).unwrap_or_default()
    )
}

/// Check a delivery. `signature` is the `webhook-signature` header: one or
/// more space-separated `v1,<base64>` values.
pub fn verify(
    secret: &str,
    id: &str,
    ts: &str,
    signature: &str,
    body: &[u8],
    now_secs: i64,
) -> bool {
    if secret.is_empty() || id.is_empty() {
        return false;
    }
    let Ok(t) = ts.parse::<i64>() else {
        return false;
    };
    if (now_secs - t).abs() > TOLERANCE_SECS {
        return false;
    }
    let given: Vec<&str> = signature
        .split_whitespace()
        .filter_map(|s| s.strip_prefix("v1,"))
        .collect();
    keys(secret).iter().any(|k| {
        let Some(expected) = hmac_b64(k, id, ts, body) else {
            return false;
        };
        given.iter().any(|g| {
            g.len() == expected.len()
                && g.bytes()
                    .zip(expected.bytes())
                    .fold(0u8, |a, (x, y)| a | (x ^ y))
                    == 0
        })
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// One-time purchase (top-up).
    Purchase,
    SubscriptionCreate,
    SubscriptionCycle,
    SubscriptionUpdate,
}

/// A paid order, as far as billing needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct PaidOrder {
    /// The provider's order id.
    pub provider_order: String,
    /// The order id we set in checkout metadata.
    pub order_id: Option<String>,
    pub account_id: Option<String>,
    pub kind: Option<String>,
    pub plan_id: Option<String>,
    pub billing: Option<String>,
    pub credits: Option<i64>,
    /// What the buyer paid before tax, in the currency's smallest unit.
    /// Polar's `net_amount`; its `total_amount` includes tax, which is not ours
    /// (Polar is the merchant of record), so quotes are compared with the net.
    /// `None` when the event carries neither a net amount nor a total with its tax.
    pub net_cents: Option<i64>,
    /// Lowercase ISO currency code.
    pub currency: Option<String>,
    /// Polar's product id on the order.
    pub product_id: Option<String>,
    /// Polar's checkout id, which we stored on the order as its provider ref.
    pub checkout_id: Option<String>,
    pub reason: Reason,
    pub subscription: Option<String>,
    /// When Polar created the order, in ms. A plan change is prorated at this moment.
    pub created_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PaymentEvent {
    OrderPaid(Box<PaidOrder>),
    /// Stops at period end (`at_period_end`) or now (revoked).
    SubscriptionCanceled {
        subscription: String,
        at_period_end: bool,
    },
    SubscriptionUncanceled {
        subscription: String,
    },
    SubscriptionPastDue {
        subscription: String,
    },
    SubscriptionActive {
        subscription: String,
    },
    /// A payment was refunded, in part or in full.
    OrderRefunded(Box<RefundedOrder>),
    /// A subscription changed: billing reads only its scheduled change.
    SubscriptionUpdated(Box<SubscriptionUpdate>),
    /// A dispute (chargeback) was opened or changed status.
    Dispute(Box<Dispute>),
    /// An event type billing does not act on.
    Ignored(String),
}

/// A refunded order, as far as billing needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct RefundedOrder {
    pub provider_order: String,
    pub order_id: Option<String>,
    pub account_id: Option<String>,
    /// The total refunded so far, before tax, in cents.
    pub refunded_cents: i64,
    pub net_cents: Option<i64>,
    pub subscription: Option<String>,
}

/// A `subscription.updated` event, as far as billing needs it.
#[derive(Debug, Clone, PartialEq)]
pub struct SubscriptionUpdate {
    pub subscription: String,
    pub product_id: Option<String>,
    /// The change Polar holds for the next cycle (`pending_update`), if any.
    pub pending: Option<PendingUpdate>,
}

/// Polar's `pending_update`: a plan change scheduled for the next cycle.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingUpdate {
    pub product_id: Option<String>,
    pub applies_at: i64,
}

/// Where a dispute stands. Billing freezes the order's credits while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisputeState {
    /// `early_warning`, `needs_response`, `under_review`.
    Open,
    /// Polar refunded before it escalated; the refund event takes the credits back.
    Prevented,
    Won,
    Lost,
}

/// A `dispute.created` or `dispute.updated` event.
#[derive(Debug, Clone, PartialEq)]
pub struct Dispute {
    pub id: String,
    /// Polar's order id.
    pub provider_order: String,
    pub state: DisputeState,
    /// Disputed amount before tax, in cents.
    pub amount_cents: i64,
    pub account_id: Option<String>,
}

/// An RFC 3339 time as Polar sends it (`Z` or `+00:00`), in ms.
pub fn time_ms(t: &str) -> Option<i64> {
    let t = t
        .strip_suffix("+00:00")
        .map_or_else(|| t.to_string(), |x| format!("{x}Z"));
    snapfzz_shared_core::time::parse_rfc3339(&t)
}

fn pending_update(data: &Value) -> Option<PendingUpdate> {
    let p = data.get("pending_update").filter(|v| v.is_object())?;
    Some(PendingUpdate {
        product_id: s(p, "/product_id"),
        applies_at: time_ms(&s(p, "/applies_at")?)?,
    })
}

/// Polar's `pending_update` on a subscription object (from an update reply).
pub fn subscription_pending(sub: &Value) -> Option<PendingUpdate> {
    pending_update(sub)
}

fn dispute(data: &Value) -> Result<Dispute, String> {
    let state = match s(data, "/status").as_deref() {
        Some("won") => DisputeState::Won,
        Some("lost") => DisputeState::Lost,
        Some("prevented") => DisputeState::Prevented,
        Some("early_warning" | "needs_response" | "under_review") => DisputeState::Open,
        other => return Err(format!("unknown dispute status {other:?}")),
    };
    Ok(Dispute {
        id: s(data, "/id").ok_or("dispute has no id")?,
        provider_order: s(data, "/order_id").ok_or("dispute has no order")?,
        state,
        amount_cents: data.get("amount").and_then(Value::as_i64).unwrap_or(0),
        account_id: s(data, "/customer/external_id"),
    })
}

fn s(v: &Value, ptr: &str) -> Option<String> {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty())
        .map(String::from)
}

/// Metadata values arrive as strings or numbers.
fn meta_i64(v: &Value, key: &str) -> Option<i64> {
    let m = v.pointer(&format!("/metadata/{key}"))?;
    m.as_i64()
        .or_else(|| m.as_str().and_then(|x| x.parse().ok()))
}

/// Normalise a Polar event body. `Err` when it is not JSON or has no type.
pub fn parse_event(body: &[u8]) -> Result<PaymentEvent, String> {
    let v: Value = serde_json::from_slice(body).map_err(|e| e.to_string())?;
    let ty = s(&v, "/type").ok_or("event has no type")?;
    let data = v.get("data").cloned().unwrap_or(Value::Null);
    let sub_id = || s(&data, "/id");
    Ok(match ty.as_str() {
        "order.paid" => {
            let reason = match s(&data, "/billing_reason").as_deref() {
                Some("subscription_create") => Reason::SubscriptionCreate,
                Some("subscription_cycle") => Reason::SubscriptionCycle,
                Some("subscription_update") => Reason::SubscriptionUpdate,
                _ => Reason::Purchase,
            };
            let net = data.get("net_amount").and_then(Value::as_i64).or_else(|| {
                let total = data.get("total_amount").and_then(Value::as_i64)?;
                let tax = data.get("tax_amount").and_then(Value::as_i64)?;
                total.checked_sub(tax)
            });
            PaymentEvent::OrderPaid(Box::new(PaidOrder {
                provider_order: s(&data, "/id").ok_or("order has no id")?,
                order_id: s(&data, "/metadata/order_id"),
                account_id: s(&data, "/metadata/account_id")
                    .or_else(|| s(&data, "/customer/external_id")),
                kind: s(&data, "/metadata/kind"),
                plan_id: s(&data, "/metadata/plan_id"),
                billing: s(&data, "/metadata/billing"),
                credits: meta_i64(&data, "credits"),
                net_cents: net,
                currency: s(&data, "/currency").map(|c| c.to_ascii_lowercase()),
                product_id: s(&data, "/product_id").or_else(|| s(&data, "/product/id")),
                checkout_id: s(&data, "/checkout_id"),
                reason,
                subscription: s(&data, "/subscription_id").or_else(|| s(&data, "/subscription/id")),
                created_ms: s(&data, "/created_at").and_then(|t| time_ms(&t)),
            }))
        }
        "subscription.updated" => PaymentEvent::SubscriptionUpdated(Box::new(SubscriptionUpdate {
            subscription: sub_id().ok_or("subscription has no id")?,
            product_id: s(&data, "/product_id"),
            pending: pending_update(&data),
        })),
        "dispute.created" | "dispute.updated" => PaymentEvent::Dispute(Box::new(dispute(&data)?)),
        "order.refunded" => PaymentEvent::OrderRefunded(Box::new(RefundedOrder {
            provider_order: s(&data, "/id").ok_or("order has no id")?,
            order_id: s(&data, "/metadata/order_id"),
            account_id: s(&data, "/metadata/account_id")
                .or_else(|| s(&data, "/customer/external_id")),
            refunded_cents: data
                .get("refunded_amount")
                .and_then(Value::as_i64)
                .ok_or("order has no refunded amount")?,
            net_cents: data.get("net_amount").and_then(Value::as_i64),
            subscription: s(&data, "/subscription_id").or_else(|| s(&data, "/subscription/id")),
        })),
        "subscription.canceled" => PaymentEvent::SubscriptionCanceled {
            subscription: sub_id().ok_or("subscription has no id")?,
            at_period_end: data
                .get("cancel_at_period_end")
                .and_then(Value::as_bool)
                .unwrap_or(true),
        },
        "subscription.revoked" => PaymentEvent::SubscriptionCanceled {
            subscription: sub_id().ok_or("subscription has no id")?,
            at_period_end: false,
        },
        "subscription.uncanceled" => PaymentEvent::SubscriptionUncanceled {
            subscription: sub_id().ok_or("subscription has no id")?,
        },
        "subscription.past_due" => PaymentEvent::SubscriptionPastDue {
            subscription: sub_id().ok_or("subscription has no id")?,
        },
        "subscription.active" => PaymentEvent::SubscriptionActive {
            subscription: sub_id().ok_or("subscription has no id")?,
        },
        other => PaymentEvent::Ignored(other.to_string()),
    })
}

/// Whether a `subscription.active`, `.past_due` or `.uncanceled` event may
/// change a subscription. A revoked subscription (`canceled`) never comes
/// back: a late or retried event must not undo the revocation, and a person
/// who buys again gets a new subscription through a new order.
pub fn may_revive(current_status: &str) -> bool {
    current_status != "canceled"
}

/// Why a paid order is not granted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    Currency,
    /// No amount, or less than quoted.
    Amount {
        paid: Option<i64>,
        expected: i64,
    },
    Product,
    Metadata(&'static str),
    Checkout,
}

impl Mismatch {
    pub fn code(&self) -> &'static str {
        match self {
            Mismatch::Currency => "currency",
            Mismatch::Amount { .. } => "amount",
            Mismatch::Product => "product",
            Mismatch::Metadata(f) => f,
            Mismatch::Checkout => "checkout",
        }
    }
}

/// What our own order row says the payment must look like.
#[derive(Debug, Clone, Copy)]
pub struct Expected<'a> {
    pub kind: &'a str,
    pub plan_id: Option<&'a str>,
    pub billing: Option<&'a str>,
    pub credits: Option<i64>,
    /// The quoted price before tax, in USD cents.
    pub total_usd_cents: i64,
    /// The Polar product configured for this purchase. `None` for the dev provider.
    pub product_id: Option<&'a str>,
    /// The checkout id stored on the order, when there is one.
    pub checkout_ref: Option<&'a str>,
}

fn same(field: &'static str, got: &Option<String>, want: Option<&str>) -> Result<(), Mismatch> {
    match got {
        Some(g) if Some(g.as_str()) != want => Err(Mismatch::Metadata(field)),
        _ => Ok(()),
    }
}

fn paid_at_least(o: &PaidOrder, floor: i64) -> Result<i64, Mismatch> {
    if o.currency.as_deref() != Some("usd") {
        return Err(Mismatch::Currency);
    }
    match o.net_cents {
        Some(n) if n >= floor => Ok(n - floor),
        paid => Err(Mismatch::Amount {
            paid,
            expected: floor,
        }),
    }
}

/// Check a paid order against the order we quoted. It must pay at least the
/// quote (the extra, if any, is returned so it can be logged). Anything less,
/// another currency, another product or metadata that disagrees with our row
/// is a mismatch, and the order is not granted.
pub fn check_order(o: &PaidOrder, e: &Expected) -> Result<i64, Mismatch> {
    let extra = paid_at_least(o, e.total_usd_cents)?;
    if let Some(want) = e.product_id
        && o.product_id.as_deref() != Some(want)
    {
        return Err(Mismatch::Product);
    }
    if let (Some(got), Some(want)) = (&o.checkout_id, e.checkout_ref)
        && got != want
    {
        return Err(Mismatch::Checkout);
    }
    same("kind", &o.kind, Some(e.kind))?;
    same("plan_id", &o.plan_id, e.plan_id)?;
    same("billing", &o.billing, e.billing)?;
    if o.credits.is_some() && o.credits != e.credits {
        return Err(Mismatch::Metadata("credits"));
    }
    Ok(extra)
}

/// Check a subscription cycle payment. There is no order of ours, so the
/// floor comes from the pricing config for the subscription's plan and period.
pub fn check_renewal(
    o: &PaidOrder,
    floor_cents: i64,
    product_id: Option<&str>,
) -> Result<i64, Mismatch> {
    let extra = paid_at_least(o, floor_cents)?;
    if let Some(want) = product_id
        && o.product_id.as_deref() != Some(want)
    {
        return Err(Mismatch::Product);
    }
    Ok(extra)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn signature_roundtrip_and_rejections() {
        let body = br#"{"type":"order.paid"}"#;
        let sig = sign("polar_secret", "evt_1", "1000", body);
        assert!(verify("polar_secret", "evt_1", "1000", &sig, body, 1100));
        assert!(
            !verify("polar_secret", "evt_1", "1000", &sig, b"{}", 1100),
            "body changed"
        );
        assert!(
            !verify("polar_secret", "evt_2", "1000", &sig, body, 1100),
            "id changed"
        );
        assert!(
            !verify("other", "evt_1", "1000", &sig, body, 1100),
            "wrong secret"
        );
        assert!(
            !verify(
                "polar_secret",
                "evt_1",
                "1000",
                &sig,
                body,
                1000 + TOLERANCE_SECS + 1
            ),
            "too old"
        );
        assert!(!verify("polar_secret", "evt_1", "abc", &sig, body, 1100));
        assert!(!verify("polar_secret", "evt_1", "1000", "", body, 1100));
        assert!(!verify("", "evt_1", "1000", &sig, body, 1100));
        // Several signatures in the header (key rotation): one match is enough.
        let multi = format!("v1,AAAA {sig}");
        assert!(verify("polar_secret", "evt_1", "1000", &multi, body, 1100));
    }

    /// Known answer from the Standard Webhooks spec shape: key is the decoded
    /// base64 after `whsec_`.
    #[test]
    fn standard_webhooks_secret_is_base64() {
        let raw = b"super-secret-key-bytes";
        let secret = format!("whsec_{}", B64.encode(raw));
        let body = b"{}";
        let expected = format!("v1,{}", hmac_b64(raw, "msg_1", "2000", body).unwrap());
        assert!(verify(&secret, "msg_1", "2000", &expected, body, 2000));
        // Polar's original scheme: key is the whole string.
        let legacy = sign(&secret, "msg_1", "2000", body);
        assert!(verify(&secret, "msg_1", "2000", &legacy, body, 2000));
    }

    fn order(extra: Value) -> Vec<u8> {
        let mut data = json!({
            "id": "po_1", "billing_reason": "purchase", "total_amount": 6600, "net_amount": 6000, "tax_amount": 600, "currency": "USD", "product_id": "prod_topup", "checkout_id": "co_1",
            "metadata": { "order_id": "ord_1", "account_id": "acc_1", "kind": "topup", "credits": "5000000" },
            "customer": { "external_id": "acc_1" }
        });
        if let (Some(d), Some(e)) = (data.as_object_mut(), extra.as_object()) {
            d.extend(e.clone());
        }
        serde_json::to_vec(&json!({ "type": "order.paid", "data": data })).unwrap()
    }

    #[test]
    fn parses_a_topup_order() {
        match parse_event(&order(json!({}))).unwrap() {
            PaymentEvent::OrderPaid(o) => {
                assert_eq!(o.provider_order, "po_1");
                assert_eq!(o.order_id.as_deref(), Some("ord_1"));
                assert_eq!(o.account_id.as_deref(), Some("acc_1"));
                assert_eq!(
                    (o.credits, o.net_cents, o.reason),
                    (Some(5_000_000), Some(6000), Reason::Purchase)
                );
                assert_eq!(o.subscription, None);
            }
            e => panic!("{e:?}"),
        }
    }

    #[test]
    fn parses_subscription_orders_and_account_from_the_customer() {
        let body = order(json!({
            "billing_reason": "subscription_cycle", "subscription_id": "sub_9",
            "metadata": { "kind": "subscription", "plan_id": "pro", "billing": "month" }
        }));
        match parse_event(&body).unwrap() {
            PaymentEvent::OrderPaid(o) => {
                assert_eq!(o.reason, Reason::SubscriptionCycle);
                assert_eq!(o.subscription.as_deref(), Some("sub_9"));
                assert_eq!(
                    o.account_id.as_deref(),
                    Some("acc_1"),
                    "falls back to the customer's external id"
                );
                assert_eq!(o.plan_id.as_deref(), Some("pro"));
            }
            e => panic!("{e:?}"),
        }
    }

    fn paid(extra: Value) -> PaidOrder {
        match parse_event(&order(extra)).unwrap() {
            PaymentEvent::OrderPaid(o) => *o,
            e => panic!("{e:?}"),
        }
    }

    fn quoted() -> Expected<'static> {
        Expected {
            kind: "topup",
            plan_id: None,
            billing: None,
            credits: Some(5_000_000),
            total_usd_cents: 6000,
            product_id: Some("prod_topup"),
            checkout_ref: Some("co_1"),
        }
    }

    #[test]
    fn net_amount_is_compared_not_the_total_with_tax() {
        // Total 6600 includes 600 tax: the buyer paid the quoted 6000.
        assert_eq!(check_order(&paid(json!({})), &quoted()), Ok(0));
        // Without net_amount, total minus tax gives the same figure.
        let o = paid(json!({ "net_amount": null }));
        assert_eq!(o.net_cents, Some(6000));
        // A total without tax detail cannot be trusted as net.
        let o = paid(json!({ "net_amount": null, "tax_amount": null }));
        assert_eq!(o.net_cents, None);
        assert!(matches!(
            check_order(&o, &quoted()),
            Err(Mismatch::Amount { paid: None, .. })
        ));
    }

    #[test]
    fn underpayment_is_refused_and_overpayment_is_reported() {
        let under = paid(json!({ "net_amount": 5999 }));
        assert_eq!(
            check_order(&under, &quoted()),
            Err(Mismatch::Amount {
                paid: Some(5999),
                expected: 6000
            })
        );
        let over = paid(json!({ "net_amount": 6100 }));
        assert_eq!(check_order(&over, &quoted()), Ok(100));
    }

    #[test]
    fn currency_product_checkout_and_metadata_must_agree() {
        let e = quoted();
        assert_eq!(
            check_order(&paid(json!({ "currency": "eur" })), &e),
            Err(Mismatch::Currency)
        );
        assert_eq!(
            check_order(&paid(json!({ "currency": null })), &e),
            Err(Mismatch::Currency)
        );
        assert_eq!(
            check_order(&paid(json!({ "product_id": "prod_cheap" })), &e),
            Err(Mismatch::Product)
        );
        assert_eq!(
            check_order(&paid(json!({ "product_id": null })), &e),
            Err(Mismatch::Product)
        );
        assert_eq!(
            check_order(&paid(json!({ "checkout_id": "co_other" })), &e),
            Err(Mismatch::Checkout)
        );
        let meta = |m: Value| {
            let mut base = json!({ "order_id": "ord_1", "account_id": "acc_1", "kind": "topup", "credits": "5000000" });
            base.as_object_mut()
                .unwrap()
                .extend(m.as_object().unwrap().clone());
            paid(json!({ "metadata": base }))
        };
        assert_eq!(
            check_order(&meta(json!({ "credits": "9000000" })), &e),
            Err(Mismatch::Metadata("credits"))
        );
        assert_eq!(
            check_order(&meta(json!({ "kind": "subscription" })), &e),
            Err(Mismatch::Metadata("kind"))
        );
        assert_eq!(
            check_order(&meta(json!({ "plan_id": "max" })), &e),
            Err(Mismatch::Metadata("plan_id"))
        );
        // The dev provider has no product to compare.
        let dev = Expected {
            product_id: None,
            ..e
        };
        assert_eq!(
            check_order(&paid(json!({ "product_id": null })), &dev),
            Ok(0)
        );
    }

    #[test]
    fn renewals_are_checked_against_a_floor() {
        let o = paid(json!({ "billing_reason": "subscription_cycle", "net_amount": 2000 }));
        assert_eq!(check_renewal(&o, 2000, Some("prod_topup")), Ok(0));
        assert_eq!(check_renewal(&o, 1500, None), Ok(500));
        assert_eq!(
            check_renewal(&o, 2500, None),
            Err(Mismatch::Amount {
                paid: Some(2000),
                expected: 2500
            })
        );
        assert_eq!(
            check_renewal(&o, 2000, Some("prod_pro")),
            Err(Mismatch::Product)
        );
    }

    #[test]
    fn parses_subscription_events() {
        let ev = |t: &str, extra: Value| {
            let mut d = json!({ "id": "sub_1" });
            d.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            parse_event(&serde_json::to_vec(&json!({ "type": t, "data": d })).unwrap()).unwrap()
        };
        assert_eq!(
            ev(
                "subscription.canceled",
                json!({ "cancel_at_period_end": true })
            ),
            PaymentEvent::SubscriptionCanceled {
                subscription: "sub_1".into(),
                at_period_end: true
            }
        );
        assert_eq!(
            ev("subscription.revoked", json!({})),
            PaymentEvent::SubscriptionCanceled {
                subscription: "sub_1".into(),
                at_period_end: false
            }
        );
        assert_eq!(
            ev("subscription.past_due", json!({})),
            PaymentEvent::SubscriptionPastDue {
                subscription: "sub_1".into()
            }
        );
        assert_eq!(
            ev("customer.created", json!({})),
            PaymentEvent::Ignored("customer.created".into())
        );
        assert!(parse_event(b"not json").is_err());
        assert!(parse_event(b"{}").is_err());
    }

    #[test]
    fn refund_event_is_parsed() {
        let body = serde_json::to_vec(&json!({
            "type": "order.refunded",
            "data": { "id": "po_1", "refunded_amount": 600, "net_amount": 1200,
                "metadata": { "order_id": "ord_1", "account_id": "acc_1" }, "subscription_id": "sub_1" }
        }))
        .unwrap_or_default();
        assert_eq!(
            parse_event(&body),
            Ok(PaymentEvent::OrderRefunded(Box::new(RefundedOrder {
                provider_order: "po_1".into(),
                order_id: Some("ord_1".into()),
                account_id: Some("acc_1".into()),
                refunded_cents: 600,
                net_cents: Some(1200),
                subscription: Some("sub_1".into()),
            })))
        );
        assert!(parse_event(br#"{"type":"order.refunded","data":{"id":"po_1"}}"#).is_err());
    }

    #[test]
    fn order_time_and_scheduled_changes_and_disputes_are_parsed() {
        match parse_event(&order(
            json!({ "created_at": "2026-12-07T03:14:03.407355Z" }),
        ))
        .unwrap()
        {
            PaymentEvent::OrderPaid(o) => {
                assert_eq!(o.created_ms, time_ms("2026-12-07T03:14:03.407Z"))
            }
            e => panic!("{e:?}"),
        }
        assert_eq!(
            time_ms("2027-01-07T03:13:55+00:00"),
            time_ms("2027-01-07T03:13:55Z")
        );
        let ev = |t: &str, d: Value| {
            parse_event(&serde_json::to_vec(&json!({ "type": t, "data": d })).unwrap())
        };
        let upd = ev(
            "subscription.updated",
            json!({ "id": "sub_1", "product_id": "prod_pro", "pending_update": {
                "applies_at": "2027-01-07T03:13:55.317708Z", "product_id": "prod_lite" } }),
        );
        assert_eq!(
            upd,
            Ok(PaymentEvent::SubscriptionUpdated(Box::new(
                SubscriptionUpdate {
                    subscription: "sub_1".into(),
                    product_id: Some("prod_pro".into()),
                    pending: Some(PendingUpdate {
                        product_id: Some("prod_lite".into()),
                        applies_at: time_ms("2027-01-07T03:13:55.317Z").unwrap_or(0),
                    }),
                }
            )))
        );
        let cleared = ev(
            "subscription.updated",
            json!({ "id": "sub_1", "pending_update": null }),
        );
        assert!(matches!(cleared, Ok(PaymentEvent::SubscriptionUpdated(u)) if u.pending.is_none()));
        let d = |status: &str| {
            ev(
                "dispute.updated",
                json!({ "id": "dp_1", "order_id": "po_1", "status": status, "amount": 2900,
                    "customer": { "external_id": "acc_1" } }),
            )
        };
        for (status, state) in [
            ("needs_response", DisputeState::Open),
            ("early_warning", DisputeState::Open),
            ("under_review", DisputeState::Open),
            ("won", DisputeState::Won),
            ("lost", DisputeState::Lost),
            ("prevented", DisputeState::Prevented),
        ] {
            match d(status) {
                Ok(PaymentEvent::Dispute(x)) => {
                    assert_eq!(
                        (x.state, x.provider_order.as_str(), x.amount_cents),
                        (state, "po_1", 2900)
                    );
                    assert_eq!(x.account_id.as_deref(), Some("acc_1"));
                }
                e => panic!("{e:?}"),
            }
        }
        assert!(d("weird").is_err());
    }

    #[test]
    fn a_revoked_subscription_stays_revoked() {
        assert!(!may_revive("canceled"));
        assert!(may_revive("active"));
        assert!(may_revive("past_due"));
    }
}
