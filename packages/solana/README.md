# Solana domain

Solana APIs on the API engine (ADR-027). Worker `snapfzz-solana-chain` (gateway binding `CHAIN_SOLANA`). Node: the RPC resolver (ADR-042) uses the secret `RPC_SOLANA_MAINNET` when set, else the public directory.

Live: `solana.card.launch`, a launch card with name, ticker, mint, a security checklist and stats. Send supply and both authority flags and the call is pure; leave any out and the mint account is read once from mainnet.

Vectors in `vectors/` hold real mainnet mint accounts (BONK, USDC) recorded from `getAccountInfo`. Regenerate outputs with `cargo run --release -p snapfzz-solana-core --example solana_vectors`.
