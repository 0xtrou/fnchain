# DEC-060 · What replaces the vanity perk and the vanity gacha reward

- Status: Open
- Raised: 2026-12-06 (follows DEC-059).
- **Question:** `vanity_easy` (benefit, one free easy vanity address a month on `multi.vanity.address`) and `vanity_medium` (gacha reward, one free medium `evm.create2.salt` job) give free hosted GPU jobs. With no hosted GPU (DEC-059) they have nothing to give. What replaces them: remove them, or swap them for another benefit and reward of similar value?
- **Notes:**
  - List values today: USD 19 a month for the benefit, USD 79 for the reward (`packages/pricing`).
  - Changing them follows the `pricing-config` skill; `bun run config:check` must pass.
  - The catalog also needs a way to mark a tool as free and local (see ADR-040), through the `catalog-update` skill.
- **Needed by:** Before the vanity tools ship in the CLI.
- Decided by: — (Founder)
- Depends on: DEC-059, ADR-004, ADR-040
- To decide: write a new DEC record that supersedes this one.
