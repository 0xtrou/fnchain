# DEC-042 · One credit is USD 0.01

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("đổi hệ số credits xuống còn 1000 thay vì 1000000", then picked the option below)
- Supersedes: the credit value in ADR-003 (about USD 0.00001)
- Depends on: ADR-003, ADR-004

## Decision
Redenominate the credit so that **1 credit = USD 0.01** at list price. Every credit number a customer sees becomes 1000× smaller: LITE 3,000, PRO 20,000, MAX 100,000 credits a month; top-ups and overage priced per 1,000 credits; test keys 100 credits a month; gacha credit rewards ÷1000. Per-call prices become fractions: instant 0.001, light 0.005, document 0.02, heavy 0.05, container 0.5.

The economics stay exactly the same. How the code stores this without floats is [ADR-029](../adrs/ADR-029-credit-redenominated-to-one-cent.md).
