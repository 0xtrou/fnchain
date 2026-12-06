# DEC-067 · A +5% credits perk and a +25% credits reward replace the vanity ones

- Status: Decided
- Decided: 2026-12-06 by Founder
- **Decision:**
  - The perk `vanity_easy` is replaced by `credits_bonus_5`, "+5% credits": every monthly credit grant is 5% larger (LITE 3,150, PRO 21,000, MAX 105,000 credits). It needs LITE or higher and costs one benefit slot. List value USD 10 a month.
  - The draw reward `vanity_medium` is replaced by `credits_bonus_25_month`, "+25% credits this month", rarity epic: bonus credits of 25% of the plan's monthly credits, valid until the end of the current credit period. It uses the existing `credits_pct` effect. The rarity weights do not change.
  - The perk applies on every grant, including the monthly grants of a yearly plan.
- **Why:** the vanity tools are free and run in the CLI (DEC-062, DEC-063), so there are no hosted jobs left to give.
- Decided by: Founder
- Depends on: DEC-059, DEC-062, DEC-063, ADR-004, ADR-041
- Supersedes: DEC-060 (for these two replacements)
