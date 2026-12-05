# ADR-006 · Never touch private keys or custody funds

- Status: Accepted
- Date: 2026-12-03

## Context
Holding keys or funds turns an API business into a custody business with licensing and hack risk.

## Decision
- No endpoint accepts, generates, stores or logs private keys, seeds or mnemonics. Tx builders return unsigned transactions; signing happens on the client.
- Vanity addresses use the split-key method: the customer sends a public key and receives an offset to combine locally.
- Request validation rejects key-like inputs (`forbidden_secret`) and logs redact them.
- The platform does not broadcast transactions in v1 and never holds customer funds. Stablecoin payments to us go to our own addresses ([ADR-011](ADR-011-payments-polar-and-stablecoins.md)).

## Consequences
- Simpler compliance and smaller blast radius.
- Some convenience features (managed signing, relaying) are out of scope.
