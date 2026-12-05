//! Feedback error codes (ADR-020, ADR-026).

snapfzz_shared_core::errors! {
    INVALID_TOKEN = "feedback.invalid_token", Unauthorized, retryable: false, since: "0.1.0",
        title: "Feedback link is not valid",
        description: "The token in the feedback URL is malformed, was not issued by us, or was altered.",
        fix: "Use the `X-Feedback-Url` header (or `error.feedback_url`) of the response you want to report, unchanged.";
    EXPIRED = "feedback.expired", Gone, retryable: false, since: "0.1.0",
        title: "Feedback link expired",
        description: "Feedback links work for 7 days after the request.",
        fix: "Make the call again and use the new response's feedback URL, or report through the dashboard.";
    ALREADY_SUBMITTED = "feedback.already_submitted", Conflict, retryable: false, since: "0.1.0",
        title: "Feedback already sent for this request",
        description: "A feedback URL works once. A report for this request is already stored.",
        fix: "Make the call again to get a new feedback URL if you have another report.";
    SECRET_DETECTED = "feedback.secret_detected", InvalidInput, retryable: false, since: "0.1.0",
        title: "Report contains something that looks like a secret",
        description: "The text has an API key, session token, private key, seed phrase or similar. We never accept or store those (ADR-006). The report was not saved and the feedback link still works.",
        fix: "Remove the secret from `message` and `expected`, then send the report again. Describe the problem without credentials.";
}
