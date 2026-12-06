# DEC-050 · No overage: plans and top-ups are prepaid, calls stop when credits run out

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("Overage thì cứ như logic của seitrace workspace đi em")
- Supersedes: the overage parts of FR-CR-6 and FR-BL-1 (SRS), and of ADR-011 (Polar for overage)
- Depends on: DEC-042 (credit is USD 0.01), ADR-029

## Decision
Follow the Seitrace workspace model (CaviesLabs/seitrace-workspace, `pricing-package`): a customer has the credits they have paid for, and nothing is billed afterwards.
1. No overage. Plans carry no `overage_usd_per_thousand_credits`, there is no spending cap setting, and no overage invoice is ever created.
2. A call spends the plan's monthly credits first, then prepaid top-up credits. When both are empty the call fails with `insufficient_credits` and costs nothing; the customer tops up or upgrades.
3. Top-ups stay as they are: prepaid, one price for every plan, they stack and never expire.
4. A lapsed or past-due plan keeps only what is already on the account (top-ups); nothing is owed later.

## Consequences
- Removes post-paid collection, the overage invoices for Odoo, and the cap UI and API.
- PRO and MAX lose their cheaper per-credit overage price; their value is the larger monthly grant, perks and draws.
- SRS FR-CR-6 and FR-BL-1, pricing page, legal terms, blog pricing facts and console docs are updated to match.
