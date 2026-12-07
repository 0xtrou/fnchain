# MEM-050 · End-to-end round on the local stack, and payments on the Polar sandbox

- Date: 2026-12-07. Source: a full local run (`bun run dev:stack`, engine host on loopback) and the Polar sandbox (`sandbox-api.polar.sh`, token `SNAPFZZ_POLAR_SANDBOX_API_KEY`). Related: MEM-036, MEM-047, ADR-045, ADR-046, DEC-070

## Facts
- **Polar refuses a second subscription by default.** `subscription_settings.allow_multiple_subscriptions` is `false` on both the sandbox organization and the production `snapfzz` organization (read-only check on 2026-12-07). A plan change is a new checkout, and billing cancels the old subscription when the new one is paid; with the setting off, Polar's checkout stops at "You already have an active subscription", so no upgrade or downgrade can be paid. `scripts/polar-setup.ts` now sets the setting (sandbox done; for production the founder runs the script, or sets it in the Polar dashboard, before the first plan change).
- **Webhooks can be replayed by hand.** When Polar cannot reach the stack, `tests/e2e-payments/webhook-replay.test.ts` makes a real sandbox checkout through the app, pays it with the 4242 test card in Chromium, reads the order or subscription back from the sandbox API and delivers the event signed with the dev webhook secret. It proves: one grant per order (same event id gives `duplicate`, a new event id for the same order grants nothing), top-up credits, upgrade and downgrade, renewal (monthly credits back to the plan amount), cancel, refund claw-back (a top-up loses its prepaid credits, a fully refunded plan ends), and refusals of a wrong order, a short amount, a foreign account and a short renewal.
- **Sign-in is limited to 20 requests a minute per address** (`burst-sign-in`, ADR-033). Tests that create accounts send a random `CF-Connecting-IP` each, or they hit 429.
- **A user's jackpot limits live in the AccountDO** (`jackpot_log`), not in D1. A test moves a spin back in time by updating that SQLite file under `.dev-state/persist`.
- **The dev stack called production's toolchain.** The EVM Worker's `EVM_CONTAINERS_ORIGIN` in `wrangler.toml` is `https://containers.snapfzz.com`; `scripts/dev.ts` now points it at loopback. The solana and util Workers were not in the contract table, so the dev stack could not run the render APIs; they are now (ports 8797 and 8798).
- **Public RPC changes two old assumptions.** With internet, `evm.sig.verify` on evm:1 and a job on evm:10 succeed instead of failing; the e2e tests accept both outcomes.
- **Solana has one live API** (`solana.card.launch`); its vectors with an `rpc` need Solana mainnet RPC.

## Not covered
- Real passkeys (needs a WebAuthn authenticator and a real domain as relying party), x402 payments, credit expiry after 4 hours (the clock lives in the AccountDO alarm), and the real Polar webhook delivery (`polar webhook listen`, `bun run test:payments`).
