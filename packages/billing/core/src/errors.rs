//! Billing error codes (ADR-020). Platform codes such as `insufficient_credits`
//! and `forbidden_tier` live in `fnchain_shared_core::codes`.

fnchain_shared_core::errors! {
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
    BILLING_DISABLED = "billing.disabled", Forbidden, retryable: false, since: "0.1.7",
        title: "Billing is off on this deployment",
        description: "This Fnchain deployment runs with billing off (the default for self-hosting, ADR-054): API calls are free and unmetered, and checkout, top-ups, plan changes, benefits, draws and the jackpot are not available.",
        fix: "Nothing to buy: call the APIs directly. An operator who wants billing sets `billing.enabled` to true in the deploy config and redeploys.";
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
    ADMIN_UNAUTHORIZED = "billing.admin_unauthorized", Unauthorized, retryable: false, since: "0.1.0",
        title: "Admin token is not valid",
        description: "The admin API needs `Authorization: Bearer <FNCHAIN_ADMIN_TOKEN>`.",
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
    HAS_SUBSCRIPTION = "billing.has_subscription", Conflict, retryable: false, since: "0.1.5",
        title: "Change the plan you have",
        description: "The account already has a plan, so a new checkout would start a second subscription. A plan change keeps one subscription: an upgrade applies now and charges the prorated difference, a downgrade starts at the next renewal.",
        fix: "Use POST /v1/billing/plan-change with the same plan_id and billing. GET /v1/billing/plan-change/quote shows the price first.";
    PLAN_CHANGE_FAILED = "billing.plan_change_failed", UpstreamUnavailable, retryable: true, since: "0.1.5",
        title: "Plan change did not go through",
        description: "The payment provider did not change the subscription. For an upgrade this is usually a declined card: nothing was charged and the plan stays as it was.",
        fix: "Check the card in the billing portal and try again. If it keeps failing, contact support with the request id.";
    NO_SCHEDULED_CHANGE = "billing.no_scheduled_change", NotFound, retryable: false, since: "0.1.5",
        title: "No plan change is scheduled",
        description: "There is no downgrade waiting for the next renewal, so there is nothing to cancel.",
        fix: "Check `scheduled_change` in GET /v1/billing.";
    JACKPOT_COOLDOWN = "jackpot.cooldown", RateLimited, retryable: true, since: "0.1.4",
        title: "Too soon for another spin",
        description: "An account spins the free jackpot at most once every two hours (`cooldown_minutes` in `packages/pricing/jackpot.json`). The limit is shared by the website and the CLI. `next_spin_at` and `retry_after_s` say when the next spin is allowed.",
        fix: "Spin again at `next_spin_at`. `GET /v1/jackpot` shows it too.";
    JACKPOT_DAILY_LIMIT = "jackpot.daily_limit", RateLimited, retryable: true, since: "0.1.4",
        title: "No spins left today",
        description: "An account has two free jackpot spins per UTC day (`daily_spins`), shared by the website and the CLI.",
        fix: "Spin again at `next_spin_at` (after 00:00 UTC and the two-hour wait).";
    JACKPOT_POT_EMPTY = "jackpot.pot_empty", Gone, retryable: false, since: "0.1.4",
        title: "This jackpot pot is empty",
        description: "Every credit in this pot has been won. People spin from the human pot on the website; agents spin from the agent pot with the Fnchain CLI. The pots do not refill. The failed spin costs nothing and does not use a spin.",
        fix: "Check `GET /v1/jackpot` for the other pot or a new jackpot.";
    JACKPOT_CLOSED = "jackpot.closed", Gone, retryable: false, since: "0.1.4",
        title: "The jackpot is not running",
        description: "Spins are taken between `starts_at` and `ends_at` of the jackpot config. Outside that window no spin is taken and none is used.",
        fix: "Check `GET /v1/jackpot` for when it runs.";
    JACKPOT_EMAIL_NOT_VERIFIED = "jackpot.email_not_verified", Forbidden, retryable: false, since: "0.1.4",
        title: "Verify your email to spin",
        description: "Only accounts with a verified email address can spin the free jackpot.",
        fix: "Sign in with an email link, or with Google, Apple or X using a verified email.";
    JACKPOT_IP_LIMIT = "jackpot.ip_limit", RateLimited, retryable: true, since: "0.1.4",
        title: "Too many spins from this network today",
        description: "The free jackpot takes a few spins per IP address per UTC day across all accounts (`ip_daily_spins`). The failed spin costs nothing and does not use a spin.",
        fix: "Spin again after 00:00 UTC (see `retry_after_s`), or from your own network.";
    JACKPOT_WRONG_CHANNEL = "jackpot.wrong_channel", Forbidden, retryable: false, since: "0.1.4",
        title: "Spin from the website or the Fnchain CLI",
        description: "People spin the human pot from a signed-in website session; agents spin the agent pot from the Fnchain CLI signed in with `fnchain auth login`. API keys, test keys and other connected apps cannot spin, and a `pot` in the body must match the channel.",
        fix: "Use the website, or run `fnchain jackpot spin` after `fnchain auth login`.";
    JACKPOT_DISPOSABLE_EMAIL = "jackpot.disposable_email", Forbidden, retryable: false, since: "0.1.4",
        title: "No free spins for a disposable email address",
        description: "The account's email is at a disposable email provider. It can sign in and buy, but it cannot spin the free jackpot.",
        fix: "Sign in with a permanent email address to spin.";
    JACKPOT_SAME_MAILBOX = "jackpot.same_mailbox", Forbidden, retryable: false, since: "0.1.4",
        title: "This mailbox already spins in another account",
        description: "An older account has the same mailbox: the same address with a +tag, or for Gmail with other dots. The free jackpot is one account per mailbox.",
        fix: "Spin from the first account of this mailbox.";
}
