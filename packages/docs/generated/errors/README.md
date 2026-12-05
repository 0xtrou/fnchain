# Error codes

<!-- Generated from code by gbx-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

Every error has a broad `type`, which sets the HTTP status, and an exact `code`. Branch on `code`. Failed calls never cost credits (FR-CR-2).

```json
{
  "error": {
    "code": "invalid_input",
    "docs": "https://gumpbox.com/docs/errors/invalid_input",
    "field": "tx",
    "fix": "Fix the named field and send the request again. Failed calls cost no credits.",
    "message": "Field tx must be 0x-prefixed hex.",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```

| Code | Type | Status | Retry | Title |
|---|---|---|---|---|
| [`invalid_json`](invalid_json.md) | `invalid_input` | 400 | no | Request body is not valid JSON |
| [`invalid_input`](invalid_input.md) | `invalid_input` | 400 | no | Input is not valid |
| [`body_too_large`](body_too_large.md) | `invalid_input` | 400 | no | Request body is larger than 1 MB |
| [`missing_key`](missing_key.md) | `unauthorized` | 401 | no | No API key was sent |
| [`invalid_key`](invalid_key.md) | `unauthorized` | 401 | no | API key is not valid |
| [`invalid_session`](invalid_session.md) | `unauthorized` | 401 | no | Session is not valid |
| [`insufficient_credits`](insufficient_credits.md) | `insufficient_credits` | 402 | no | Not enough credits |
| [`spending_cap_reached`](spending_cap_reached.md) | `insufficient_credits` | 402 | no | Spending cap reached |
| [`forbidden_tier`](forbidden_tier.md) | `forbidden_tier` | 403 | no | This plan cannot use this tier |
| [`forbidden_benefit`](forbidden_benefit.md) | `forbidden_tier` | 403 | no | Benefit needs a higher plan |
| [`forbidden`](forbidden.md) | `forbidden` | 403 | no | Not allowed |
| [`internal_only`](internal_only.md) | `forbidden` | 403 | no | Internal endpoint |
| [`route_not_found`](route_not_found.md) | `not_found` | 404 | no | No API at this path |
| [`api_not_available`](api_not_available.md) | `not_found` | 404 | no | API is listed but not live yet |
| [`api_version_not_found`](api_version_not_found.md) | `not_found` | 404 | no | No such version of this API |
| [`api_version_sunset`](api_version_sunset.md) | `gone` | 410 | no | This version of the API has been retired |
| [`invalid_version`](invalid_version.md) | `invalid_input` | 400 | no | Version header is not valid |
| [`not_found`](not_found.md) | `not_found` | 404 | no | Resource not found |
| [`conflict`](conflict.md) | `conflict` | 409 | no | Conflicts with the current state |
| [`no_pulls_left`](no_pulls_left.md) | `conflict` | 409 | no | No draws left |
| [`no_subscription`](no_subscription.md) | `conflict` | 409 | no | No active plan |
| [`rate_limited`](rate_limited.md) | `rate_limited` | 429 | yes | Too many requests |
| [`upstream_unavailable`](upstream_unavailable.md) | `upstream_unavailable` | 503 | yes | A service we depend on is not answering |
| [`job_failed`](job_failed.md) | `job_failed` | 500 | yes | Job failed |
| [`internal`](internal.md) | `internal` | 500 | yes | Internal error |
| [`identity.magic_link_invalid`](identity.magic_link_invalid.md) | `unauthorized` | 401 | no | Sign-in link is not valid |
| [`identity.too_many_keys`](identity.too_many_keys.md) | `conflict` | 409 | no | Too many API keys |
| [`identity.email_rate_limited`](identity.email_rate_limited.md) | `rate_limited` | 429 | yes | Too many sign-in emails |
| [`identity.invalid_token`](identity.invalid_token.md) | `unauthorized` | 401 | no | Access token is not valid |
| [`identity.oauth_invalid_request`](identity.oauth_invalid_request.md) | `invalid_input` | 400 | no | OAuth request is malformed |
| [`identity.oauth_invalid_client`](identity.oauth_invalid_client.md) | `unauthorized` | 401 | no | OAuth client is not known |
| [`identity.oauth_invalid_grant`](identity.oauth_invalid_grant.md) | `invalid_input` | 400 | no | Authorization code or refresh token is not valid |
| [`identity.oauth_unsupported_grant_type`](identity.oauth_unsupported_grant_type.md) | `invalid_input` | 400 | no | Grant type is not supported |
| [`identity.oauth_invalid_scope`](identity.oauth_invalid_scope.md) | `invalid_input` | 400 | no | Scope is not supported |
| [`identity.oauth_invalid_redirect_uri`](identity.oauth_invalid_redirect_uri.md) | `invalid_input` | 400 | no | Redirect URI is not allowed |
| [`identity.oauth_invalid_client_metadata`](identity.oauth_invalid_client_metadata.md) | `invalid_input` | 400 | no | Client metadata is not valid |
| [`identity.oauth_client_unreachable`](identity.oauth_client_unreachable.md) | `invalid_input` | 400 | yes | Client metadata document could not be fetched |
| [`usage.invalid_range`](usage.invalid_range.md) | `invalid_input` | 400 | no | Usage range is not valid |
| [`agents.unknown_resource`](agents.unknown_resource.md) | `not_found` | 404 | no | No such resource |
| [`agents.unknown_action`](agents.unknown_action.md) | `not_found` | 404 | no | No such action |
| [`agents.unknown_version`](agents.unknown_version.md) | `not_found` | 404 | no | No such version |
| [`agents.invalid_arguments`](agents.invalid_arguments.md) | `invalid_input` | 400 | no | Tool arguments are not valid |
| [`feedback.invalid_token`](feedback.invalid_token.md) | `unauthorized` | 401 | no | Feedback link is not valid |
| [`feedback.expired`](feedback.expired.md) | `gone` | 410 | no | Feedback link expired |
| [`feedback.already_submitted`](feedback.already_submitted.md) | `conflict` | 409 | no | Feedback already sent for this request |
| [`feedback.secret_detected`](feedback.secret_detected.md) | `invalid_input` | 400 | no | Report contains something that looks like a secret |
