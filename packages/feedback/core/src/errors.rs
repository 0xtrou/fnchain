//! Feedback error codes (ADR-020, ADR-026).

fnchain_shared_core::errors! {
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
        description: "The text has an API key, session token, private key, seed phrase or similar. We never accept or store those (ADR-006). The report or reply was not saved. A feedback link still works after a rejected report.",
        fix: "Remove the secret from `message`, `expected` or `body`, then send it again. Describe the problem without credentials.";
    TICKET_NOT_FOUND = "feedback.ticket_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Feedback ticket not found",
        description: "No ticket with this id belongs to the signed-in account. A ticket of another account looks the same.",
        fix: "Pick a ticket from the list in Feedback.";
    TICKET_FULL = "feedback.ticket_full", Conflict, retryable: false, since: "0.1.0",
        title: "Ticket has too many messages",
        description: "A ticket holds at most 200 messages. Longer conversations belong in a new report.",
        fix: "Send a new report through the feedback URL of a later response.";
    ADMIN_UNAUTHORIZED = "feedback.admin_unauthorized", Unauthorized, retryable: false, since: "0.1.0",
        title: "Admin token is not valid",
        description: "The team endpoints need `Authorization: Bearer <FNCHAIN_ADMIN_TOKEN>`.",
        fix: "Use the service token configured for the admin app.";
}
