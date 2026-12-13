//! Security error codes (ADR-020, ADR-033). Raised by the guard on every public
//! Worker and by the security Worker's admin routes.

fnchain_shared_core::errors! {
    BANNED = "security.banned", Forbidden, retryable: false, since: "0.1.0",
        title: "Access blocked",
        description: "The address, client, email or account is blocked by the Fnchain team. Requests are refused until the block is lifted.",
        fix: "If you think this is a mistake, write to the Fnchain team from another channel and include the request id.";
    REFUSED = "security.refused", Forbidden, retryable: false, since: "0.1.0",
        title: "Request refused",
        description: "The path asks for something no Fnchain service serves, such as a configuration file or another server's admin page.",
        fix: "Call a documented endpoint. See the API reference.";
    TOO_MANY_REQUESTS = "security.too_many_requests", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many requests from this address",
        description: "This address sent too many requests to a sensitive endpoint (sign-in, app registration, feedback, unknown keys) in a short time.",
        fix: "Wait for `retry_after_s` seconds, then try again. Send a valid key: valid keys are never counted.";
    ADMIN_UNAUTHORIZED = "security.admin_unauthorized", Unauthorized, retryable: false, since: "0.1.0",
        title: "Admin token is not valid",
        description: "The security admin endpoints need `Authorization: Bearer <FNCHAIN_ADMIN_TOKEN>`.",
        fix: "Use the service token configured for the admin app.";
    BAN_NOT_FOUND = "security.ban_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Ban not found",
        description: "No ban with this id exists. It may have been removed already.",
        fix: "List the bans and pick an id from the list.";
}

/// A security code another Worker answered with, kept as sent (MEM-034).
/// Identity refuses a banned account's session with `security.banned`; the
/// Workers that resolve sessions through identity pass it on instead of
/// reporting an upstream outage.
pub fn forwarded(body: &serde_json::Value) -> Option<fnchain_shared_core::ApiError> {
    let code = body.pointer("/error/code")?.as_str()?;
    let def = ALL.iter().find(|d| d.code == code)?;
    let message = body
        .pointer("/error/message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(def.title);
    Some(fnchain_shared_core::ApiError::new(def, message.to_string()))
}

#[cfg(test)]
mod forwarded_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_a_security_code() {
        let e = forwarded(&json!({"error": {"code": "security.banned", "message": "blocked"}}));
        assert_eq!(e.map(|e| e.def.code), Some("security.banned"));
    }

    #[test]
    fn ignores_other_codes() {
        assert!(forwarded(&json!({"error": {"code": "invalid_session"}})).is_none());
        assert!(forwarded(&json!({"ok": true})).is_none());
    }
}
