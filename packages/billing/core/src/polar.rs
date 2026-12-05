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
    pub amount_usd_cents: i64,
    pub reason: Reason,
    pub subscription: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PaymentEvent {
    OrderPaid(PaidOrder),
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
    /// An event type billing does not act on.
    Ignored(String),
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
            let amount = data
                .get("total_amount")
                .or_else(|| data.get("net_amount"))
                .and_then(Value::as_i64)
                .unwrap_or(0);
            PaymentEvent::OrderPaid(PaidOrder {
                provider_order: s(&data, "/id").ok_or("order has no id")?,
                order_id: s(&data, "/metadata/order_id"),
                account_id: s(&data, "/metadata/account_id")
                    .or_else(|| s(&data, "/customer/external_id")),
                kind: s(&data, "/metadata/kind"),
                plan_id: s(&data, "/metadata/plan_id"),
                billing: s(&data, "/metadata/billing"),
                credits: meta_i64(&data, "credits"),
                amount_usd_cents: amount,
                reason,
                subscription: s(&data, "/subscription_id").or_else(|| s(&data, "/subscription/id")),
            })
        }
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
            "id": "po_1", "billing_reason": "purchase", "total_amount": 6000,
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
                    (o.credits, o.amount_usd_cents, o.reason),
                    (Some(5_000_000), 6000, Reason::Purchase)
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
}
