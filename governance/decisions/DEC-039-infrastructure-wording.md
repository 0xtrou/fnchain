# DEC-039 · Public wording: blockchain infrastructure, not crypto

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: none
- Depends on: DEC-034, ADR-001

## Decision
The founder asked for professional wording on every public page: "on chain, blockchains… avoid crypto, mining… which are risky", with QuickNode's Core API page as the tone reference. Later: "ok đổi airdrop trong catalog luôn em nhé".

- Public copy, metadata, catalog names and routes use infrastructure words: blockchain, on-chain, networks, transactions, signatures, smart contracts, data, developers, teams.
- They avoid: crypto, cryptocurrency, mining, coins, trading, airdrop, and gambling or hype words. A network or protocol name (EVM, Solana, pump.fun as a decoded program) is a fact and stays.
- Catalog changes, made before any of these APIs shipped (so no id was live):
  - `evm.merkle.airdrop` → `evm.merkle.distribution` (`POST /v1/evm/merkle/distribution`), group `dist` "Phân phối theo lô";
  - `/v1/crypto/timelock/*` → `/v1/timelock/*`, `/v1/crypto/vrf/*` → `/v1/vrf/*`, `/v1/crypto/bls/aggregate` → `/v1/evm/bls/aggregate` (the route now matches the id `evm.bls.aggregate`);
  - the matching benefit and gacha reward names say "Merkle distribution".

## Consequences
- New catalog entries and copy follow this list. The `gumpbox-wording` rules still apply on top.
