//! Usage error codes (ADR-020).

snapfzz_shared_core::errors! {
    INVALID_RANGE = "usage.invalid_range", InvalidInput, retryable: false, since: "0.1.0",
        title: "Usage range is not valid",
        description: "`days` must be 1 to 90, `limit` 1 to 200, and `mode` live or test.",
        fix: "Send a value inside the range.";
}
