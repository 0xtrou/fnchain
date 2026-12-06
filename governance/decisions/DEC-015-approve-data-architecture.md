# DEC-015 · Data architecture approved

- Status: Decided
- Decided: 2026-12-05 by Founder ("duyệt ADR-0014 luôn").
- **Decision:**
- One Worker per module, with split write stores and a CQRS read path (ADR-014).
- There is no TypeScript ingest Worker. Rust calls the Basin Pipelines binding through `wasm-bindgen`, with HTTP ingest as the fallback.
- Decided by: Founder
- Depends on: ADR-014, ADR-015, ADR-016
- Supersedes: Q-15 (old open question)
