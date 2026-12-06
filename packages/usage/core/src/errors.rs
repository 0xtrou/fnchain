//! Usage error codes (ADR-020).

snapfzz_shared_core::errors! {
    INVALID_RANGE = "usage.invalid_range", InvalidInput, retryable: false, since: "0.1.0",
        title: "Usage range is not valid",
        description: "`days` must be 1 to 90, `limit` 1 to 200, and `mode` live or test.",
        fix: "Send a value inside the range.";
    INVALID_FILTER = "usage.invalid_filter", InvalidInput, retryable: false, since: "0.1.0",
        title: "Log filter is not valid",
        description: "A filter, sort or time value of `GET /v1/logs` is not one the log accepts. The `field` property names it.",
        fix: "Use the values the field allows: `status` as 2xx, 4xx, 5xx or a code from 100 to 599, `channel` as http, mcp or x402, `mode` as live or test, `sort` from the documented list, `from` and `to` as Unix milliseconds or RFC 3339.";
    INVALID_CURSOR = "usage.invalid_cursor", InvalidInput, retryable: false, since: "0.1.0",
        title: "Log cursor is not valid",
        description: "The `cursor` was not issued for this sort and direction, or it was changed.",
        fix: "Send the `next_cursor` of the previous page with the same `sort` and `dir`, or start again without a cursor.";
    LOG_NOT_FOUND = "usage.log_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Request not found in the log",
        description: "No request with this id belongs to the account, or it is older than the year the log keeps.",
        fix: "Check the request id (`X-Request-Id` of the response) and open it within a year.";
    LOG_EXPIRED = "usage.log_expired", Gone, retryable: false, since: "0.1.0",
        title: "Stored request and response are gone",
        description: "The request is in the log index, but its stored request and response could not be found. They are written a few seconds after the call.",
        fix: "Wait a few seconds if the call is new. Otherwise the record is not available.";
    LOGS_EXPORT_NOT_INCLUDED = "usage.logs_export_not_included", Forbidden, retryable: false, since: "0.1.0",
        title: "Logs export is not on the account",
        description: "`GET /v1/logs/export` needs the benefit `logs_export` on the account. The account does not have it, or its trial ended.",
        fix: "Pick the Logs export benefit in the app, or use the Logs page and `GET /v1/logs` to read single requests.";
}
