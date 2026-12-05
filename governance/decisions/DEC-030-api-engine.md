# DEC-030 · Build APIs with a factory/builder engine

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Depends on: DEC-027 (API versions as products)
- Supersedes: none

## Decision
"Nên build theo factory abstraction luôn em nhé. Factory/builder. Giống engine luôn."

Every API is declared with a builder and registered in a per-domain engine that dispatches calls, runs golden vectors and produces docs. Recorded in [ADR-027](../adrs/ADR-027-api-engine-factory-builder.md).
