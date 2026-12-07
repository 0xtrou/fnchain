# ADR-046 · The free jackpot lives in billing: AccountDO orders spins, one D1 batch moves the pot

- Status: Accepted
- Date: 2026-12-06
- Depends on: DEC-070, ADR-004, ADR-016, ADR-028, ADR-036

## Context
DEC-070 gives away 100,000 credits in two pots, two spins per account per UTC day, two hours apart, with a per-IP cap. Billing owns credits and the `AccountDO` is the only writer of a balance (FR-CR-3). The web app and the CLI already call the billing Worker directly (console API §4) and identity already tells billing whether a request came from a website session or the CLI connection (`auth.via`, ADR-036). Spins must not overspend a pot under concurrency and must not grant twice on a retry.

## Decision
- **No new Worker.** `GET /v1/jackpot` and `POST /v1/jackpot/spin` are routes of `snapfzz-billing-billing`. The config is `packages/pricing/jackpot.json`, read by `snapfzz_billing_core::jackpot` (it is not part of the pricing hash that raw events carry, so adding it does not re-price usage) and by the web app; `config:check` validates it.
- **Channel decides the pot.** A website session spins the human pot; a CLI token (`auth.via = "cli"`, an `agt_` connection) spins the agent pot. API keys and test keys are refused with `jackpot.wrong_channel`; other OAuth apps are already refused by identity. A `pot` in the body must match the channel.
- **Verified email.** Identity's `/internal/principal` reports `email_verified`. Every account today is created from a verified email (magic link, or a provider that says the email is verified), so it is `true`; billing refuses a spin without it (`jackpot.email_not_verified`).
- **AccountDO orders one account's spins.** `POST /jackpot-spin` on `{account}:live` checks the limits from its own `jackpot_log` table, rolls with the Worker CSPRNG and writes a pending row with no await in between, so two concurrent spins of one account cannot both pass. A retry with the same `Idempotency-Key` returns the same spin. A pending row left by a failure is settled before the next check.
- **One D1 batch per spin.** The pot (`jackpot_pot`) and the spin (`jackpot_spin`) change in one D1 batch, which is one transaction and serialised by D1's single writer: claim the spin unless the IP hash is at its daily cap, take `MIN(remaining, prize)` from a pot with credits left, mark the spin won with what was taken, and delete a spin that took nothing (so a failed spin does not count against the address). Every statement is a no-op when the spin already ran, so the batch can be sent again with the same spin id. Migration `0110_jackpot.sql`; pot rows are created from the config on the first spin (`{jackpot id}:{pot id}`), so a new jackpot id starts new pots.
- **Grant.** A win writes the ledger row (`reason 'grant'`, `ref jackpot:{spin id}`, bucket `bonus`) and applies a bonus lot in the same AccountDO with `expires_at` = win time + `credit_expiry_hours`. Both are keyed on the spin id. Expired credits simply expire; the pot is not refilled.
- **IP.** The web app calls billing from its server, so billing would see the web app's address for every website spin. The web app forwards the visitor's `CF-Connecting-IP` in `Snapfzz-Client-Ip`, signed in `Snapfzz-Client-Ip-Sig` (`<ms>.<HMAC-SHA256(CLIENT_IP_SECRET, "<ms>.<ip>")>`, five minutes); billing uses it when the signature checks, else its own `CF-Connecting-IP`. The address is stored only as an HMAC with `INTERNAL_SECRET` (`jackpot-ip:{ip}`).
- **Errors.** `jackpot.cooldown`, `jackpot.daily_limit` and `jackpot.ip_limit` (429, `retry_after_s`, `next_spin_at`), `jackpot.pot_empty` and `jackpot.closed` (410), `jackpot.email_not_verified` and `jackpot.wrong_channel` (403), in billing's `errors!` registry. Billing keeps its own codes when they come back from the AccountDO (MEM-034).
- **Web and CLI.** `/jackpot` is public and served on the product host (it needs the session cookie). It reuses the Draws components. The CLI adds `jackpot` and `jackpot spin`.

## Consequences
- Deploy order: migration `0110_jackpot.sql` on D1 `snapfzz-core`, then `snapfzz-billing-account` (the AccountDO code), then `snapfzz-billing-billing`, then `snapfzz-identity-auth` (for `email_verified`), then the web app. New platform secret `CLIENT_IP_SECRET` on `snapfzz-billing-billing` and the web app (`scripts/deploy.ts` generates it); no new binding.
- Until identity is deployed, billing reads `email_verified` as false and refuses every spin with `jackpot.email_not_verified`, so the order above matters.
- The per-IP cap is exact (it is inside the batch). The per-account limits are exact per account because the AccountDO orders them.
- A second jackpot is a config change: a new `id` creates new pots and keeps the old spins for the record.
