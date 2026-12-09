# ADR-053 · Payments through MoonPay Commerce

- Status: Accepted
- Date: 2026-12-09
- Supersedes: ADR-011

## Context
- ADR-011 chose Polar as merchant of record with Dodo Payments as backup. Polar and FastSpring refused Snapfzz, and Dodo's merchant policy refuses crypto-related offerings (MEM-062, MEM-064). No merchant of record we tried takes a blockchain API service.
- The founder decided to use MoonPay Commerce (DEC-078); they have opened a MoonPay account before.
- MoonPay Commerce (formerly Helio) offers checkouts, pay links and subscriptions. Crypto settles to the merchant's wallet, in USDC among others, or is auto-converted to USD, EUR or GBP in supported regions. Card buyers pay through MoonPay's on-ramp and the merchant receives crypto. Its FAQ calls each payment a direct peer-to-peer payment; refunds go through the merchant (MEM-064).
- Merchant fees are not published: a fee per transaction, with a 2% minimum for high-risk platforms and custom pricing at volume ([Helio docs, pricing and fees](https://docs.hel.io/docs/pricing-fees), read 2026-12-09).

## Decision
1. MoonPay Commerce is the payment provider for plans (monthly and yearly) and top-ups, in crypto and by card through its on-ramp.
2. It sits behind the Rust `PaymentProvider` trait of ADR-011, which stays. Plans, credits and prices still come from `packages/pricing/*.json`; the provider never decides credits.
3. Credits are granted only from MoonPay webhooks verified by signature, and each payment id grants credits once.
4. Direct stablecoins to our own addresses (ADR-011, point 3; FR-BL-2) stay in the plan and can ship beside MoonPay.
5. Polar is removed from the plan. The Polar integration code (checkout, webhooks, `scripts/polar-setup.ts`, plan changes of ADR-049) stays until the MoonPay integration replaces it, and is then removed in that change.

## Consequences
- Snapfzz is the seller of record. Sales tax, VAT, refunds, invoices and Vietnamese tax treatment of crypto revenue are ours to handle.
- Plan changes (ADR-049) were built on Polar's subscription update and need a MoonPay design: upgrades, downgrades and proration are not carried over by this ADR.
- Before building, read MoonPay Commerce's API docs for subscriptions, webhooks and their signatures, refunds and payouts, and get the merchant fee in writing. Record what is verified as a MEM note.
- Card buyers go through MoonPay's on-ramp and may be asked for identity checks by MoonPay; that step is outside Snapfzz.
