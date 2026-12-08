# DEC-076 · No customer-supplied RPC endpoint; FR-API-5 drops the `rpc_url` override

- Status: Decided
- Date: 2026-12-08
- Decided by: founder (2026-12-08, "bỏ rpc em nhé", answering DEC-075)
- Supersedes: DEC-075
- Depends on: ADR-042, DEC-004

## Evidence
- DEC-075 asked whether to build the `rpc_url` override of FR-API-5 (an optional RPC endpoint supplied by PRO and MAX customers) or to take it out of the SRS. No package has it, and no page or doc promises it.
- Built, it would let a caller choose a URL that the platform then calls. On the VPS the engine host can reach Caddy, the toolchain container and the console, so it would have needed its own hardening.
- Snapfzz does not sell RPC access. RPC is how the APIs that read chain state reach a node: through the resolver of ADR-042, the secret endpoint first and then the public directory with failover.

## Decision
- No API accepts a customer-supplied RPC endpoint. FR-API-5 no longer asks for it.
- Every API that reads chain state keeps using the resolver of ADR-042.
- DEC-004 (which RPC providers, two per chain) stays open and is not changed by this decision.

## Consequences
- Nothing changes in the code. The platform is never asked to call a URL that a caller chose, and there is no provider key in a request to keep out of the raw events.
- Which nodes serve the APIs stays a decision of the platform (DEC-004), not of the customer.
- To offer such an endpoint later is a new decision with an ADR; the security constraints are listed in DEC-075.
