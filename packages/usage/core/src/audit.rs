//! The audit object: one JSON file per request in R2 `RAW` (ADR-031), holding
//! the call's metadata and its redacted request and response. D1 `usage_call`
//! only keeps the slim index row; the exchange is read from here by id.

use serde_json::{Value, json};
use snapfzz_shared_core::credits::credits_str;
use snapfzz_shared_core::event::RawEvent;
use snapfzz_shared_core::time;

/// A request id is ours (`req_` and a short random string). Anything else is
/// refused before it is used as a key or in a query.
pub fn valid_request_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 80
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// The account's folder in R2: the account id as a slug (lowercase ASCII letters,
/// digits and single dashes), so every account has one readable, URL-safe prefix.
/// Generated ids (`acc_` and a random string) map one to one.
pub fn account_slug(account_id: &str) -> String {
    let mut out = String::with_capacity(account_id.len());
    for c in account_id.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let slug = out.trim_end_matches('-');
    if slug.is_empty() {
        "unknown".to_string()
    } else {
        slug.to_string()
    }
}

/// `audit/{account slug}/{yyyy}/{mm}/{dd}/{request_id}.json`, by the request's
/// start time. The same event always gives the same key, so a redelivery
/// overwrites the object. Account ids come from the session, never the client.
pub fn key(account_id: &str, ts_ms: i64, request_id: &str) -> String {
    let d = time::rfc3339(ts_ms);
    format!(
        "audit/{}/{}/{}/{}/{request_id}.json",
        account_slug(account_id),
        &d[0..4],
        &d[5..7],
        &d[8..10]
    )
}

/// The object for an event, or `None` for events without an exchange.
pub fn object(e: &RawEvent) -> Option<Value> {
    let x = e.exchange.as_ref()?;
    Some(json!({
        "version": 1,
        "request_id": e.event_id,
        "ts": time::rfc3339(e.ts),
        "account_id": e.account_id,
        "key_id": e.key_id,
        "mode": e.mode.as_str(),
        "api_id": e.api_id,
        "api_version": e.api_version,
        "tier": e.tier,
        "status": e.status,
        "error_code": e.error_code,
        "credits": credits_str(crate::credits_of(e)),
        "latency_ms": e.latency_ms.max(0),
        "channel": e.channel,
        "colo": e.colo,
        "pricing_version": e.pricing_version,
        "request": { "method": x.method, "path": x.path, "headers": x.request.headers, "body": x.request.body },
        "response": { "status": e.status, "headers": x.response.headers, "body": x.response.body },
    }))
}

/// What the detail endpoint returns from a stored object: the object without
/// the account id (the caller already is that account).
pub fn public(mut object: Value) -> Value {
    if let Some(m) = object.as_object_mut() {
        m.remove("account_id");
    }
    object
}

#[cfg(test)]
mod tests {
    use super::*;
    use snapfzz_shared_core::event::{Channel, Mode};
    use snapfzz_shared_core::exchange::{Body, Exchange, Message};

    fn event() -> RawEvent {
        RawEvent {
            retention_days: 30,
            event_id: "req_abc".into(),
            ts: 1_800_000_000_000,
            account_id: "acc_1".into(),
            key_id: "key_1".into(),
            mode: Mode::Live,
            api_id: "evm.tx.decode".into(),
            api_version: 1,
            tier: "instant".into(),
            status: 200,
            error_code: None,
            credits_list: 1,
            pricing_version: "p1".into(),
            lease_id: None,
            channel: Channel::Mcp,
            colo: "SIN".into(),
            latency_ms: 12,
            exchange: Some(Exchange {
                method: "POST".into(),
                path: "/v1/evm/tx/decode".into(),
                request: Message {
                    headers: Default::default(),
                    body: Body::from_bytes(br#"{"tx":"0x02"}"#),
                },
                response: Message::default(),
            }),
        }
    }

    #[test]
    fn key_has_account_day_and_request() {
        assert_eq!(
            key("acc_1", 1_800_000_000_000, "req_abc"),
            "audit/acc-1/2027/01/15/req_abc.json"
        );
    }

    #[test]
    fn account_slug_is_lowercase_and_url_safe() {
        assert_eq!(account_slug("acc_9fK2xQ"), "acc-9fk2xq");
        assert_eq!(account_slug("__Acc..1__"), "acc-1");
        assert_eq!(account_slug("../x"), "x");
        assert_eq!(account_slug("___"), "unknown");
    }

    #[test]
    fn object_has_the_exchange_and_metadata() {
        let o = object(&event()).unwrap();
        assert_eq!(o["request_id"], "req_abc");
        assert_eq!(o["channel"], "mcp");
        assert_eq!(o["credits"], "0.001");
        assert_eq!(o["request"]["method"], "POST");
        assert_eq!(o["request"]["body"]["text"], r#"{"tx":"0x02"}"#);
        assert_eq!(o["response"]["status"], 200);
        assert!(public(o).get("account_id").is_none());
    }

    #[test]
    fn events_without_an_exchange_have_no_object() {
        let mut e = event();
        e.exchange = None;
        assert!(object(&e).is_none());
    }

    #[test]
    fn request_ids_are_checked() {
        assert!(valid_request_id("req_01H-x"));
        for bad in ["", "../x", "a/b", "a b", &"a".repeat(81), "a%2e"] {
            assert!(!valid_request_id(bad), "{bad}");
        }
    }
}
