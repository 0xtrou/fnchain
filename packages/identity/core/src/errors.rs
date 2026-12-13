//! Identity error codes (ADR-020).

fnchain_shared_core::errors! {
    MAGIC_LINK_INVALID = "identity.magic_link_invalid", Unauthorized, retryable: false, since: "0.1.0",
        title: "Sign-in link is not valid",
        description: "The link expired (links last 15 minutes), was already used, or was not issued by us.",
        fix: "Request a new sign-in link.";
    MAGIC_LINK_OTHER_BROWSER = "identity.magic_link_other_browser", Unauthorized, retryable: false, since: "0.1.0",
        title: "Sign-in link opened in another browser",
        description: "A sign-in link only works in the browser that asked for it, so a link someone else sends you cannot sign you into their account.",
        fix: "Open the link in the browser where you asked for it, or ask for a new link in this one.";
    TOO_MANY_KEYS = "identity.too_many_keys", Conflict, retryable: false, since: "0.1.0",
        title: "Too many API keys",
        description: "An account can have at most 50 active keys.",
        fix: "Revoke keys you no longer use, then create a new one.";
    EMAIL_RATE_LIMITED = "identity.email_rate_limited", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many sign-in emails",
        description: "At most 5 sign-in links are sent per email address per hour.",
        fix: "Use the latest link in your inbox, or wait and try again.";
    INVALID_TOKEN = "identity.invalid_token", Unauthorized, retryable: false, since: "0.1.0",
        title: "Access token is not valid",
        description: "The OAuth access token is unknown, expired or was revoked with its connection.",
        fix: "Refresh the token, or connect the app again.";
    OAUTH_INVALID_REQUEST = "identity.oauth_invalid_request", InvalidInput, retryable: false, since: "0.1.0",
        title: "OAuth request is malformed",
        description: "A required OAuth parameter is missing or repeated, or has a value that is not allowed. The token endpoint answers with `error: invalid_request`.",
        fix: "Send every parameter the OAuth 2.1 flow requires, form-urlencoded, once.";
    OAUTH_INVALID_CLIENT = "identity.oauth_invalid_client", Unauthorized, retryable: false, since: "0.1.0",
        title: "OAuth client is not known",
        description: "The `client_id` was never registered and is not a reachable client metadata document. The token endpoint answers with `error: invalid_client`.",
        fix: "Register the client at the registration endpoint, or use an https client metadata URL.";
    OAUTH_INVALID_GRANT = "identity.oauth_invalid_grant", InvalidInput, retryable: false, since: "0.1.0",
        title: "Authorization code or refresh token is not valid",
        description: "The code or refresh token expired, was already used, was revoked, or does not match the client, redirect or PKCE verifier. The token endpoint answers with `error: invalid_grant`.",
        fix: "Start the authorization again from the app.";
    OAUTH_UNSUPPORTED_GRANT_TYPE = "identity.oauth_unsupported_grant_type", InvalidInput, retryable: false, since: "0.1.0",
        title: "Grant type is not supported",
        description: "Only `authorization_code` and `refresh_token` are supported. The token endpoint answers with `error: unsupported_grant_type`.",
        fix: "Use the authorization code flow with PKCE.";
    OAUTH_INVALID_SCOPE = "identity.oauth_invalid_scope", InvalidInput, retryable: false, since: "0.1.0",
        title: "Scope is not supported",
        description: "A requested scope is not one of `apis`, `usage`, `pay_links`, `mcp` or `offline_access`, or a refresh asks for more than was granted.",
        fix: "Ask only for supported scopes.";
    OAUTH_INVALID_REDIRECT_URI = "identity.oauth_invalid_redirect_uri", InvalidInput, retryable: false, since: "0.1.0",
        title: "Redirect URI is not allowed",
        description: "Redirect URIs must be https, or http on a loopback address (localhost, 127.0.0.1, [::1]), and must not carry a fragment or credentials. Dynamic registration answers with `error: invalid_redirect_uri`.",
        fix: "Use an https redirect URI or a loopback one.";
    OAUTH_INVALID_CLIENT_METADATA = "identity.oauth_invalid_client_metadata", InvalidInput, retryable: false, since: "0.1.0",
        title: "Client metadata is not valid",
        description: "The registration body or the client metadata document is missing `redirect_uris`, has a bad `client_id`, or asks for a grant or auth method we do not support (public clients only).",
        fix: "Send `redirect_uris` and `token_endpoint_auth_method: none`.";
    OAUTH_CLIENT_UNREACHABLE = "identity.oauth_client_unreachable", InvalidInput, retryable: true, since: "0.1.0",
        title: "Client metadata document could not be fetched",
        description: "The https `client_id` URL did not answer with a JSON document within 5 seconds, or points to a private address.",
        fix: "Host the metadata document on a public https URL and try again.";
    PASSKEY_INVALID = "identity.passkey_invalid", Unauthorized, retryable: false, since: "0.1.0",
        title: "Passkey sign-in failed",
        description: "The passkey is unknown, the challenge expired or was already used (challenges last 5 minutes), or the signature did not check out. We do not say which.",
        fix: "Try again, or sign in with another method.";
    PASSKEY_REGISTRATION_INVALID = "identity.passkey_registration_invalid", InvalidInput, retryable: false, since: "0.1.0",
        title: "Passkey could not be added",
        description: "The challenge expired or was already used, the response is for another site, or the passkey does not use ES256 (P-256). The message says which.",
        fix: "Start adding the passkey again.";
    PASSKEY_ALREADY_REGISTERED = "identity.passkey_already_registered", Conflict, retryable: false, since: "0.1.0",
        title: "Passkey is already registered",
        description: "This authenticator credential is already saved on an account.",
        fix: "Use a different authenticator, or remove the old passkey first.";
    TOO_MANY_PASSKEYS = "identity.too_many_passkeys", Conflict, retryable: false, since: "0.1.0",
        title: "Too many passkeys",
        description: "An account can have at most 20 passkeys.",
        fix: "Remove passkeys you no longer use, then add a new one.";
    PASSKEY_NOT_FOUND = "identity.passkey_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "No such passkey",
        description: "The passkey does not exist on this account.",
        fix: "List your passkeys and use one of those ids.";
    APPROVAL_REQUIRED = "identity.approval_required", Forbidden, retryable: false, since: "0.1.0",
        title: "Approval required",
        description: "This change came from the Fnchain CLI and needs your approval on the website first. The CLI files the request and waits for you.",
        fix: "Run the command again and approve the request on the page it opens, or approve it under Approvals in the console.";
    APPROVAL_INVALID = "identity.approval_invalid", Forbidden, retryable: false, since: "0.1.0",
        title: "Approval cannot be used",
        description: "The approval is not approved yet, was denied, expired, was already used, or was for a different change.",
        fix: "File a new request for exactly this change and approve it.";
    APPROVAL_NOT_FOUND = "identity.approval_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "No such approval request",
        description: "The approval request does not exist on this account.",
        fix: "List your approval requests and use one of those ids.";
    APPROVAL_NOT_PENDING = "identity.approval_not_pending", Conflict, retryable: false, since: "0.1.0",
        title: "Approval request is already settled",
        description: "The request was already approved, denied, used, cancelled, or it expired.",
        fix: "File a new request if you still want the change.";
    TOO_MANY_APPROVALS = "identity.too_many_approvals", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many pending approval requests",
        description: "An account can have at most 20 pending approval requests.",
        fix: "Approve, deny or cancel the pending requests, or wait 10 minutes for them to expire.";
    OAUTH_AUTHORIZATION_PENDING = "identity.oauth_authorization_pending", InvalidInput, retryable: true, since: "0.1.0",
        title: "Waiting for the person to enter the code",
        description: "Device sign-in (RFC 8628): the code has not been allowed or denied on the website yet.",
        fix: "Poll the token endpoint again after `interval` seconds.";
    OAUTH_SLOW_DOWN = "identity.oauth_slow_down", InvalidInput, retryable: true, since: "0.1.0",
        title: "Polling too fast",
        description: "Device sign-in: the token endpoint was polled before `interval` seconds passed.",
        fix: "Add 5 seconds to the interval and poll again.";
    OAUTH_ACCESS_DENIED = "identity.oauth_access_denied", InvalidInput, retryable: false, since: "0.1.0",
        title: "Sign-in was declined",
        description: "Device sign-in: the person denied the request on the website.",
        fix: "Start the sign-in again if this was a mistake.";
    OAUTH_EXPIRED_TOKEN = "identity.oauth_expired_token", InvalidInput, retryable: false, since: "0.1.0",
        title: "Device code expired",
        description: "Device sign-in: the code was not used within 15 minutes, or it was already exchanged.",
        fix: "Start the sign-in again to get a new code.";
    DEVICE_CODE_INVALID = "identity.device_code_invalid", InvalidInput, retryable: false, since: "0.1.0",
        title: "That code is not valid",
        description: "The code is mistyped, expired (codes last 15 minutes), or was already answered.",
        fix: "Check the code in your terminal, or run `fnchain auth login` again for a new one.";
    SESSION_REQUIRED = "identity.session_required", Forbidden, retryable: false, since: "0.1.0",
        title: "Sign in on the website for this",
        description: "Approving requests, connecting apps and adding passkeys are only done signed in on the website, never with a CLI token.",
        fix: "Open the console in your browser and do it there.";
    TURNSTILE_FAILED = "identity.turnstile_failed", InvalidInput, retryable: false, since: "0.1.0",
        title: "Security check failed",
        description: "Starting a sign-in needs a Cloudflare Turnstile check. The token was missing, expired (tokens last 5 minutes), already used, issued for another site or action, or rejected by Cloudflare. A token works once.",
        fix: "Reload the page, complete the security check and send the form again.";
    TURNSTILE_UNAVAILABLE = "identity.turnstile_unavailable", UpstreamUnavailable, retryable: true, since: "0.1.0",
        title: "Security check could not be verified",
        description: "Cloudflare did not answer the check in time or answered with an error. The request is refused, never let through.",
        fix: "Try again in a moment with a fresh check.";
    DISPOSABLE_EMAIL = "identity.disposable_email", Forbidden, retryable: false, since: "0.1.4",
        title: "No free test credits for a disposable email address",
        description: "The account's email is at a disposable email provider. It can sign in, buy a plan or top-up and use live keys, but it gets no free test credits, so it cannot create test keys.",
        fix: "Create a live key, or sign in with a permanent email address.";
    SAME_MAILBOX = "identity.same_mailbox", Forbidden, retryable: false, since: "0.1.4",
        title: "Free test credits are used by another account",
        description: "An older account has the same mailbox: the same address with a +tag, or for Gmail with other dots. Free test credits go to one account per mailbox. This account can still buy and use live keys.",
        fix: "Create a live key, or use test keys in the first account of this mailbox.";
}

/// Most active keys per account.
pub const MAX_ACTIVE_KEYS: i64 = 50;
/// Most passkeys per account.
pub const MAX_PASSKEYS: i64 = 20;
/// Most magic links per email per hour.
pub const MAX_LINKS_PER_HOUR: i64 = 5;

/// Authorization codes live 10 minutes and work once.
pub const AUTH_CODE_TTL_MS: i64 = 10 * 60 * 1000;
/// OAuth access tokens live 1 hour.
pub const ACCESS_TOKEN_TTL_MS: i64 = 60 * 60 * 1000;
/// Refresh tokens live 30 days from their last use and rotate on every use.
pub const REFRESH_TOKEN_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
/// Largest daily limit a person can set, in USD cents ($100,000).
pub const MAX_DAILY_LIMIT_USD_CENTS: i64 = 10_000_000;
