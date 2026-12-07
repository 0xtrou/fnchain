# DEC-070 · A free public jackpot with a human pot and an agent pot

- Status: Decided
- Decided: 2026-12-06 by Founder
- **Decision:**
  - A free public jackpot to bring in users (freemium, no card). Budget 100,000 credits in two separate pots: **Humans** 50,000 credits (spins from the website, signed-in session) and **Agents** 50,000 credits (spins only from the `snapfzz` CLI signed in with `snapfzz auth login`, the CLI OAuth connection; not API keys, not the website).
  - Per account: at most 2 spins per UTC day and at least 2 hours between spins. The limit is shared across the website and the CLI (one account may use both pots).
  - Every spin wins. Prizes by weight: 50 credits 50%, 100 credits 30%, 250 credits 14%, 500 credits 5%, 1,000 credits 1% (expected value 125 credits).
  - A pot holding less than the rolled prize gives what is left. An empty pot is closed and the page says so.
  - Won credits go to the bonus bucket and expire 4 hours after the win. Expired credits do not return to the pot.
  - The roll is on the server with a CSPRNG. The spin, the pot decrement and the grant are atomic and idempotent: no overspend under concurrency, no double grant on a retry. Every spin is stored (account, pot, prize, time, channel, hashed IP).
  - Anti-abuse: only accounts with a verified email spin; a per-IP cap (4 spins per IP per UTC day across accounts, from config); live credits only, test mode does not apply. A failed spin costs nothing and does not use the daily allowance.
  - API: `GET /v1/jackpot` (public: pots, total, recent wins masked like `a•••@g•••`, prize table; signed in also the next spin time and spins left) and `POST /v1/jackpot/spin` (the pot follows the sign-in channel).
  - Web: a public page `/jackpot` with the two pot bars, a spin animation, the win, a 4-hour countdown on the credits, the next-spin countdown and one line on how agents play. An entry point under the home hero and in the app nav. No extra rules or legal text (ADR-004); the 4-hour expiry is stated once.
  - CLI: `snapfzz jackpot` (status) and `snapfzz jackpot spin` (animation on a terminal, `--json` for agents, cooldown exits as rate limited).
  - Founder update the same day: `/jackpot` looks exactly like the Draws page and reuses its components; `snapfzz jackpot spin` mirrors `snapfzz draws pull`.
- **How:** [ADR-046](../adrs/ADR-046-free-jackpot-in-billing.md). Numbers live in `packages/pricing/jackpot.json`.
- Decided by: Founder
- Depends on: ADR-004, ADR-010, ADR-029, ADR-036, DEC-042
