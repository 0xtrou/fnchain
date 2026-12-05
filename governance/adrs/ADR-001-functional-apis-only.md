# ADR-001 · Sell pure functional APIs only

- Status: Accepted
- Date: 2026-12-03

## Context
Early ideas included detection and data-moat products: address poisoning detection, wallet labels and clusters, token rug scores, drainer databases. They need years of accumulated labels and constant curation. The owner rejected them and asked for APIs shaped like "pdf → image": a clear input, a clear output, scaling with compute and logic.

## Decision
Every product API is a stateless function: input → output. It may read chain state through RPC to do its job, but it does not sell stored datasets, labels, risk scores or detection verdicts.

Value comes from:
- correctness across many chains and protocols (decoders, quotes, fee math, tx builders),
- compute the customer does not want to run (containers, GPU, ZK proving, rendering),
- one consistent API across EVM, Solana, TON, Sui and Bitcoin.

## Consequences
- No indexer or data warehouse is needed for v1.
- Every API can be tested with fixed vectors.
- Moat comes from breadth and correctness ("hard to copy" flags in the catalog), not from data.
- Proposals for detection or labelling products are out of scope unless a new ADR supersedes this one.
