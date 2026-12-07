# DEC-072 · Free grants once per mailbox, none for disposable email addresses

- Status: Decided
- Decided: 2026-12-07 by Founder
- **Decision:**
  - The free grants are the monthly test credits (test keys, `plans.json` `test_mode`) and the free jackpot (DEC-070).
  - An address at a disposable email provider can sign in and buy (plans, top-ups, live keys), but gets no free grants: it cannot create test keys (`identity.disposable_email`) or spin the jackpot (`jackpot.disposable_email`).
  - One mailbox gets the free grants once. Plus-addressing is folded for every domain (`a+x@d` is `a@d`) and, for Gmail, the dots too (`a.b@googlemail.com` is `ab@gmail.com`). The oldest account of a mailbox keeps the grants; later ones get `identity.same_mailbox` and `jackpot.same_mailbox`.
  - The list of disposable domains is vendored data with its source and date, refreshed with a script: the disposable-email-domains project (CC0).
  - No extra legal text in the UI: the jackpot page shows one plain line, the error message says the rest.
- **How:** `snapfzz_identity_core::free_grants`, `packages/identity/core/data/disposable-domains.json` (`bun run identity:disposable`), migration `0011_email_canonical.sql`; identity's `/internal/principal` reports `free_grants` and `free_grants_block` to billing.
- Decided by: Founder (security follow-ups of MEM-047, finding 8)
- Depends on: DEC-070, ADR-046, ADR-033
