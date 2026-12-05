//! Billing error codes (ADR-020). Platform codes such as `insufficient_credits`
//! and `forbidden_tier` live in `snapfzz_shared_core::codes`.

snapfzz_shared_core::errors! {
    UNKNOWN_PLAN = "billing.unknown_plan", InvalidInput, retryable: false, since: "0.1.0",
        title: "No such plan",
        description: "The plan id is not one of lite, pro or max.",
        fix: "Use a plan id from GET /v1/pricing.";
    TOPUP_OUT_OF_RANGE = "billing.topup_out_of_range", InvalidInput, retryable: false, since: "0.1.0",
        title: "Top-up amount is not allowed",
        description: "A top-up must be between the minimum and the maximum, in whole steps. The limits are in `topup` of the pricing config.",
        fix: "Send a credits amount inside the limits, in multiples of the step.";
    ALREADY_SUBSCRIBED = "billing.already_subscribed", Conflict, retryable: false, since: "0.1.0",
        title: "Already on this plan",
        description: "The account already has an active subscription to this plan and billing period.",
        fix: "Pick another plan or billing period, or top up credits instead.";
    CHECKOUT_UNAVAILABLE = "billing.checkout_unavailable", UpstreamUnavailable, retryable: true, since: "0.1.0",
        title: "Checkout is not available",
        description: "The payment provider did not create a checkout, or no product is configured for this purchase.",
        fix: "Retry in a moment. If it keeps failing, contact support with the request id.";
    DAILY_LIMIT_REACHED = "billing.daily_limit_reached", RateLimited, retryable: true, since: "0.1.0",
        title: "Connection reached its daily limit",
        description: "The person who connected this app set a daily spending limit, and this call would take today's credits past it. Days are UTC. Calls that cost no credits still work.",
        fix: "Wait until the limit resets at 00:00 UTC (see `retry_after_s`), or ask the account owner to raise the limit under Connections.";
    WEBHOOK_SIGNATURE_INVALID = "billing.webhook_signature_invalid", Unauthorized, retryable: false, since: "0.1.0",
        title: "Webhook signature is not valid",
        description: "The webhook is missing its signature headers, is older than five minutes, or was not signed with our webhook secret.",
        fix: "Check the webhook secret on the provider and on the Worker.";
    WEBHOOK_PAYLOAD_INVALID = "billing.webhook_payload_invalid", InvalidInput, retryable: false, since: "0.1.0",
        title: "Webhook payload is not understood",
        description: "The webhook body is not JSON or does not carry the fields the handler needs.",
        fix: "Check the event type and the metadata sent with the checkout.";
    PAY_LINK_INVALID = "billing.pay_link_invalid", NotFound, retryable: false, since: "0.1.0",
        title: "Payment link is not valid",
        description: "The link expired (links last 24 hours), was altered, or points to an account that no longer exists.",
        fix: "Ask the agent or the sender for a new payment link.";
    TOO_MANY_BENEFITS = "billing.too_many_benefits", InvalidInput, retryable: false, since: "0.1.0",
        title: "More benefits than slots",
        description: "The selection has more benefits than the plan has slots (plus slots won from draws).",
        fix: "Pick fewer benefits, or upgrade for more slots.";
    BENEFIT_UNAVAILABLE = "billing.benefit_unavailable", InvalidInput, retryable: false, since: "0.1.0",
        title: "Benefit cannot be picked yet",
        description: "The benefit is listed but the server does not apply its effect yet, or the id does not exist.",
        fix: "Pick a benefit marked available in GET /v1/pricing.";
    BENEFIT_CHANGE_USED = "billing.benefit_change_used", Conflict, retryable: false, since: "0.1.0",
        title: "Benefits already changed this period",
        description: "The selection can be changed once per billing period (FR-BN-2).",
        fix: "Wait for the next renewal, or change plan.";
    INVALID_CAP = "billing.invalid_cap", InvalidInput, retryable: false, since: "0.1.0",
        title: "Spending cap is not valid",
        description: "The cap is overage credits allowed per period. It must be zero (no overage), a positive whole number, or null (no cap).",
        fix: "Send cap_credits as a whole number of credits, or null.";
    ADMIN_UNAUTHORIZED = "billing.admin_unauthorized", Unauthorized, retryable: false, since: "0.1.0",
        title: "Admin token is not valid",
        description: "The admin API needs `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`.",
        fix: "Use the service token configured for the admin app.";
    RESERVATION_NOT_FOUND = "billing.reservation_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Reservation not found",
        description: "The reservation was already committed or released, or expired after 60 seconds and was released by the alarm.",
        fix: "Nothing to do: an expired reservation costs no credits.";
    INVALID_GRANT = "billing.invalid_grant", InvalidInput, retryable: false, since: "0.1.0",
        title: "Grant is not valid",
        description: "A grant needs a non-zero delta, a known bucket and a `ref` that makes it idempotent.",
        fix: "Send delta, bucket (monthly, bonus or prepaid), reason and ref.";
    DEV_PAYMENTS_OFF = "billing.dev_payments_off", NotFound, retryable: false, since: "0.1.0",
        title: "Dev payments are off",
        description: "The dev payment provider only runs when DEV_PAYMENTS=1.",
        fix: "Use the real checkout URL.";
    ORDER_NOT_PAYABLE = "billing.order_not_payable", Conflict, retryable: false, since: "0.1.0",
        title: "Order cannot be paid",
        description: "The order is already paid, failed or expired.",
        fix: "Start a new checkout.";
}
