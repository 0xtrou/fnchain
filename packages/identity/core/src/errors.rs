//! Identity error codes (ADR-020).

gbx_shared_core::errors! {
    MAGIC_LINK_INVALID = "identity.magic_link_invalid", Unauthorized, retryable: false, since: "0.1.0",
        title: "Sign-in link is not valid",
        description: "The link expired (links last 15 minutes), was already used, or was not issued by us.",
        fix: "Request a new sign-in link.";
    TOO_MANY_KEYS = "identity.too_many_keys", Conflict, retryable: false, since: "0.1.0",
        title: "Too many API keys",
        description: "An account can have at most 50 active keys.",
        fix: "Revoke keys you no longer use, then create a new one.";
    EMAIL_RATE_LIMITED = "identity.email_rate_limited", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many sign-in emails",
        description: "At most 5 sign-in links are sent per email address per hour.",
        fix: "Use the latest link in your inbox, or wait and try again.";
}

/// Most active keys per account.
pub const MAX_ACTIVE_KEYS: i64 = 50;
/// Most magic links per email per hour.
pub const MAX_LINKS_PER_HOUR: i64 = 5;
