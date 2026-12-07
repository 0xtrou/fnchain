//! Approvals for sensitive console changes asked for from the CLI (ADR-036).
//!
//! The CLI cannot make a sensitive change by itself. It files a request with the
//! exact change; the person approves it on the website, signed in; the CLI then
//! makes the change once, with the approval id. The change must match the
//! request field for field, so an approval for one thing never pays for another.
//! Pure: the auth Worker stores rows and the owning Worker consumes them.

use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use snapfzz_shared_core::ApiError;

use crate::errors::MAX_DAILY_LIMIT_USD_CENTS;

/// A pending request can be approved for 10 minutes.
pub const PENDING_TTL_MS: i64 = 10 * 60 * 1000;
/// An approved request must be used within 10 minutes of the approval.
pub const APPROVED_TTL_MS: i64 = 10 * 60 * 1000;
/// Most pending requests per account, so a runaway script cannot flood the page.
pub const MAX_PENDING: i64 = 20;
/// The request header that carries the approval id on the real call.
pub const HEADER: &str = "Snapfzz-Approval";

/// Which Worker carries out an action. It consumes the approval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Identity,
    Billing,
}

/// One action that needs an approval when it comes from the CLI.
pub struct Action {
    pub id: &'static str,
    pub owner: Owner,
    /// The fields of the change, in a fixed order.
    fields: &'static [Field],
}

#[derive(Clone, Copy)]
enum Field {
    /// A resource id: 1 to 64 characters of `[A-Za-z0-9_]`.
    Id,
    /// API key name: 1 to 60 characters after trimming.
    Name,
    /// `live` or `test`.
    Mode,
    /// Daily limit in USD cents, or null for none.
    Limit,
    /// A plan id: 1 to 32 characters of `[a-z0-9_]`.
    Plan,
    /// `month` or `year`.
    Billing,
    /// Whole credits, 1 or more, as digits.
    Credits,
}

impl Field {
    fn key(self) -> &'static str {
        match self {
            Field::Id => "id",
            Field::Name => "name",
            Field::Mode => "mode",
            Field::Limit => "daily_limit_usd_cents",
            Field::Plan => "plan_id",
            Field::Billing => "billing",
            Field::Credits => "credits",
        }
    }
}

pub const ACTIONS: [Action; 11] = [
    Action {
        id: "keys.create",
        owner: Owner::Identity,
        fields: &[Field::Name, Field::Mode],
    },
    Action {
        id: "keys.roll",
        owner: Owner::Identity,
        fields: &[Field::Id],
    },
    Action {
        id: "keys.revoke",
        owner: Owner::Identity,
        fields: &[Field::Id],
    },
    Action {
        id: "connections.update",
        owner: Owner::Identity,
        fields: &[Field::Id, Field::Limit],
    },
    Action {
        id: "connections.revoke",
        owner: Owner::Identity,
        fields: &[Field::Id],
    },
    Action {
        id: "passkeys.delete",
        owner: Owner::Identity,
        fields: &[Field::Id],
    },
    Action {
        id: "billing.checkout",
        owner: Owner::Billing,
        fields: &[Field::Plan, Field::Billing],
    },
    Action {
        id: "billing.topup",
        owner: Owner::Billing,
        fields: &[Field::Credits],
    },
    Action {
        id: "billing.cancel",
        owner: Owner::Billing,
        fields: &[],
    },
    Action {
        id: "billing.plan_change",
        owner: Owner::Billing,
        fields: &[Field::Plan, Field::Billing],
    },
    Action {
        id: "billing.plan_change_cancel",
        owner: Owner::Billing,
        fields: &[],
    },
];

pub fn action(id: &str) -> Result<&'static Action, ApiError> {
    ACTIONS.iter().find(|a| a.id == id).ok_or_else(|| {
        ApiError::invalid(
            "action",
            "This action does not need an approval, or does not exist.",
        )
    })
}

fn slug(v: &str, max: usize) -> bool {
    !v.is_empty()
        && v.len() <= max
        && v.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

fn resource_id(v: &str) -> bool {
    !v.is_empty() && v.len() <= 64 && v.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn field(f: Field, v: Option<&Value>) -> Result<Value, ApiError> {
    let key = f.key();
    let bad = |msg: &str| ApiError::invalid(format!("payload.{key}"), msg);
    let text = || v.and_then(Value::as_str);
    match f {
        Field::Id => match text() {
            Some(s) if resource_id(s) => Ok(Value::from(s)),
            _ => Err(bad("Give the id of the item to change.")),
        },
        Field::Name => match text().map(str::trim) {
            Some(s) if !s.is_empty() && s.chars().count() <= 60 => Ok(Value::from(s)),
            _ => Err(bad("Name must be 1 to 60 characters.")),
        },
        Field::Mode => match text() {
            Some(s @ ("live" | "test")) => Ok(Value::from(s)),
            _ => Err(bad("Mode must be live or test.")),
        },
        Field::Limit => match v {
            None | Some(Value::Null) => Ok(Value::Null),
            Some(n) => match n.as_i64() {
                Some(c) if (1..=MAX_DAILY_LIMIT_USD_CENTS).contains(&c) => Ok(Value::from(c)),
                _ => Err(bad(
                    "Daily limit must be from 1 cent to $100,000, or null for none.",
                )),
            },
        },
        Field::Plan => match text() {
            Some(s) if slug(s, 32) => Ok(Value::from(s)),
            _ => Err(bad("Give a plan id.")),
        },
        Field::Billing => match text() {
            Some(s @ ("month" | "year")) => Ok(Value::from(s)),
            _ => Err(bad("Billing must be month or year.")),
        },
        Field::Credits => {
            let digits = match v {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) if n.is_u64() => n.to_string(),
                _ => String::new(),
            };
            let ok = !digits.is_empty()
                && digits.len() <= 12
                && digits.bytes().all(|b| b.is_ascii_digit())
                && !digits.starts_with('0');
            if ok {
                Ok(Value::from(digits))
            } else {
                Err(bad("Credits must be a whole number of 1 or more."))
            }
        }
    }
}

/// The change, checked and reduced to the action's fields in their fixed order.
/// Unknown fields are refused, so nothing rides along unseen.
#[derive(Debug, Clone, PartialEq)]
pub struct Change {
    pub action: &'static str,
    pub fields: Vec<(&'static str, Value)>,
}

pub fn change(action_id: &str, payload: &Value) -> Result<Change, ApiError> {
    let a = action(action_id)?;
    let empty = Map::new();
    let obj = match payload {
        Value::Object(m) => m,
        Value::Null => &empty,
        _ => {
            return Err(ApiError::invalid(
                "payload",
                "Payload must be a JSON object.",
            ));
        }
    };
    if let Some(extra) = obj
        .keys()
        .find(|k| !a.fields.iter().any(|f| f.key() == k.as_str()))
    {
        return Err(ApiError::invalid(
            format!("payload.{extra}"),
            "This field is not part of the action.",
        ));
    }
    let fields = a
        .fields
        .iter()
        .map(|f| Ok((f.key(), field(*f, obj.get(f.key()))?)))
        .collect::<Result<Vec<_>, ApiError>>()?;
    Ok(Change {
        action: a.id,
        fields,
    })
}

impl Change {
    /// Canonical JSON: fields in the action's order, no whitespace.
    pub fn canonical(&self) -> String {
        let parts: Vec<String> = self
            .fields
            .iter()
            .map(|(k, v)| format!("{}:{}", Value::from(*k), v))
            .collect();
        format!("{{{}}}", parts.join(","))
    }

    /// What is compared when the approval is used.
    pub fn hash(&self) -> String {
        let mut h = Sha256::new();
        h.update(self.action.as_bytes());
        h.update(b"\n");
        h.update(self.canonical().as_bytes());
        hex::encode(h.finalize())
    }

    pub fn get(&self, key: &str) -> Option<&Value> {
        self.fields.iter().find(|(k, _)| *k == key).map(|(_, v)| v)
    }

    fn text(&self, key: &str) -> String {
        match self.get(key) {
            Some(Value::String(s)) => s.clone(),
            Some(v) => v.to_string(),
            None => String::new(),
        }
    }

    /// One plain sentence for the approval page. Detail (key names, prices)
    /// is added by the page from the account's own data.
    pub fn summary(&self) -> String {
        match self.action {
            "keys.create" => format!(
                "Create a {} API key named \"{}\".",
                self.text("mode"),
                self.text("name")
            ),
            "keys.roll" => format!(
                "Roll API key {}. The current secret stops working.",
                self.text("id")
            ),
            "keys.revoke" => format!(
                "Revoke API key {}. Calls with it stop working.",
                self.text("id")
            ),
            "connections.update" => match self.get("daily_limit_usd_cents") {
                Some(Value::Number(n)) => {
                    let c = n.as_i64().unwrap_or(0);
                    format!(
                        "Set the daily limit of connection {} to ${}.{:02}.",
                        self.text("id"),
                        c / 100,
                        c % 100
                    )
                }
                _ => format!("Remove the daily limit of connection {}.", self.text("id")),
            },
            "connections.revoke" => {
                format!("Disconnect {}. Its tokens stop working.", self.text("id"))
            }
            "passkeys.delete" => format!("Remove passkey {} from your account.", self.text("id")),
            "billing.checkout" => format!(
                "Change your plan to {}, billed every {}.",
                self.text("plan_id").to_uppercase(),
                self.text("billing")
            ),
            "billing.topup" => format!("Buy {} credits.", self.text("credits")),
            "billing.cancel" => "Cancel your plan at the end of the current period.".into(),
            "billing.plan_change" => format!(
                "Change your plan to {}, billed every {}. An upgrade charges the difference today; a downgrade starts at renewal.",
                self.text("plan_id").to_uppercase(),
                self.text("billing")
            ),
            "billing.plan_change_cancel" => {
                "Keep your current plan: cancel the scheduled change.".into()
            }
            other => other.into(),
        }
    }
}

/// Request states. Only `approved` can be used, and only once.
pub const STATES: [&str; 6] = [
    "pending",
    "approved",
    "denied",
    "used",
    "cancelled",
    "expired",
];

/// The state a row shows at `now`: past its deadline, pending and approved read as expired.
pub fn state_at(stored: &str, expires_at: i64, now: i64) -> &'static str {
    let s = STATES
        .iter()
        .copied()
        .find(|s| *s == stored)
        .unwrap_or("expired");
    if matches!(s, "pending" | "approved") && expires_at <= now {
        "expired"
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_order_and_trim() {
        let c = change("keys.create", &json!({"mode": "live", "name": "  ci  "})).unwrap();
        assert_eq!(c.canonical(), r#"{"name":"ci","mode":"live"}"#);
        let d = change("keys.create", &json!({"name": "ci", "mode": "live"})).unwrap();
        assert_eq!(c.hash(), d.hash());
        assert_eq!(c.summary(), "Create a live API key named \"ci\".");
    }

    #[test]
    fn hash_binds_action_and_fields() {
        let roll = change("keys.roll", &json!({"id": "key_1"})).unwrap();
        let revoke = change("keys.revoke", &json!({"id": "key_1"})).unwrap();
        let other = change("keys.roll", &json!({"id": "key_2"})).unwrap();
        assert_ne!(roll.hash(), revoke.hash());
        assert_ne!(roll.hash(), other.hash());
    }

    #[test]
    fn refuses_extra_and_bad_fields() {
        assert!(change("keys.roll", &json!({"id": "key_1", "x": 1})).is_err());
        assert!(change("keys.roll", &json!({"id": "key 1"})).is_err());
        assert!(change("keys.roll", &json!({"id": "key_7Hq2"})).is_ok());
        assert!(change("keys.create", &json!({"name": "", "mode": "live"})).is_err());
        assert!(change("keys.create", &json!({"name": "a", "mode": "prod"})).is_err());
        assert!(change("nope", &json!({})).is_err());
        assert!(change("keys.roll", &json!([1])).is_err());
    }

    #[test]
    fn limits_and_credits() {
        let none = change("connections.update", &json!({"id": "grt_1"})).unwrap();
        assert_eq!(
            none.canonical(),
            r#"{"id":"grt_1","daily_limit_usd_cents":null}"#
        );
        assert_eq!(
            none.summary(),
            "Remove the daily limit of connection grt_1."
        );
        let set = change(
            "connections.update",
            &json!({"id": "grt_1", "daily_limit_usd_cents": 1250}),
        )
        .unwrap();
        assert_eq!(
            set.summary(),
            "Set the daily limit of connection grt_1 to $12.50."
        );
        assert!(
            change(
                "connections.update",
                &json!({"id": "g", "daily_limit_usd_cents": 0})
            )
            .is_err()
        );
        let a = change("billing.topup", &json!({"credits": 1000})).unwrap();
        let b = change("billing.topup", &json!({"credits": "1000"})).unwrap();
        assert_eq!(a.hash(), b.hash());
        assert!(change("billing.topup", &json!({"credits": "0"})).is_err());
        assert!(change("billing.topup", &json!({"credits": "1.5"})).is_err());
        assert!(change("billing.topup", &json!({"credits": -3})).is_err());
    }

    #[test]
    fn cancel_takes_nothing() {
        let c = change("billing.cancel", &Value::Null).unwrap();
        assert_eq!(c.canonical(), "{}");
        assert_eq!(action("billing.cancel").unwrap().owner, Owner::Billing);
    }

    #[test]
    fn states_expire() {
        assert_eq!(state_at("pending", 10, 5), "pending");
        assert_eq!(state_at("pending", 10, 10), "expired");
        assert_eq!(state_at("approved", 10, 11), "expired");
        assert_eq!(state_at("used", 10, 11), "used");
        assert_eq!(state_at("weird", 10, 1), "expired");
    }
}
