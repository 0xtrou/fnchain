# ADR-011 · Payments through Polar plus direct stablecoins

- Status: Proposed (confirm Polar account approval for this business)
- Date: 2026-12-03

## Context
The owner has no US company, so Stripe directly is not an option. A merchant of record (MoR) sells on our behalf, handles global sales tax/VAT and pays out to us.

Findings (December 2026, re-verify before launch):
- **Polar** is a MoR; customers pay Polar and Polar pays out through Stripe Connect Express. Its official supported-countries page lists **Vietnam** for payouts. It has subscriptions, usage-based billing (meters) and credits, which match our credit model. Its acceptable-use policy prohibits some financial services (for example crypto mining services) and follows Stripe's restricted-business list, so the account review must accept "developer APIs for blockchain data".
- **Dodo Payments** is a MoR with a Vietnam market page, but whether it pays out to Vietnamese merchants was not confirmed from its docs. It prohibits crypto exchanges and unlicensed money transmission (we are neither).
- **Paddle** is another MoR; third-party sources say it prohibits "cryptocurrency schemes" — check its policy before relying on it.

## Decision
1. **Primary: Polar** for card subscriptions (LITE/PRO/MAX, annual), overage and top-ups. Describe the business as a developer API / SaaS. Avoid "mining" wording in product names (use "address generation" for vanity/CREATE2).
2. **Backup: Dodo Payments**, integrated behind the same billing interface, enabled only after confirming Vietnam payouts and account approval.
3. **Direct stablecoins** (USDT/USDC on TRON, EVM, Solana, TON) for plans and top-ups, with +5% bonus credits, received to our own addresses and confirmed by our own chain logic.
4. Billing code talks to a `PaymentProvider` trait in Rust so providers can change without touching plans or credits.

## Consequences
- No US entity needed; tax handled by the MoR for card payments.
- Account approval is the main risk: get Polar's written confirmation before building the billing UI.
- Stablecoin revenue needs our own accounting and tax treatment in Vietnam.
