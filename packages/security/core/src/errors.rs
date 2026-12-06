//! Security error codes (ADR-020, ADR-033). Raised by the guard on every public
//! Worker and by the security Worker's admin routes.

snapfzz_shared_core::errors! {
    BANNED = "security.banned", Forbidden, retryable: false, since: "0.1.0",
        title: "Access blocked",
        description: "The address, client, email or account is blocked by the Snapfzz team. Requests are refused until the block is lifted.",
        fix: "If you think this is a mistake, write to the Snapfzz team from another channel and include the request id.";
    REFUSED = "security.refused", Forbidden, retryable: false, since: "0.1.0",
        title: "Request refused",
        description: "The path asks for something no Snapfzz service serves, such as a configuration file or another server's admin page.",
        fix: "Call a documented endpoint. See the API reference.";
    TOO_MANY_REQUESTS = "security.too_many_requests", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many requests from this address",
        description: "This address sent too many requests to a sensitive endpoint (sign-in, app registration, feedback, unknown keys) in a short time.",
        fix: "Wait for `retry_after_s` seconds, then try again. Send a valid key: valid keys are never counted.";
    ADMIN_UNAUTHORIZED = "security.admin_unauthorized", Unauthorized, retryable: false, since: "0.1.0",
        title: "Admin token is not valid",
        description: "The security admin endpoints need `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`.",
        fix: "Use the service token configured for the admin app.";
    BAN_NOT_FOUND = "security.ban_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Ban not found",
        description: "No ban with this id exists. It may have been removed already.",
        fix: "List the bans and pick an id from the list.";
}
