# @snapfzz-api/contracts

Every contract, ABI, IDL, address and test contract the platform uses, in one place ([ADR-051](../../governance/adrs/ADR-051-contracts-abis-and-idls-in-packages-contracts.md)). It is data, like [`catalog`](../catalog) and [`pricing`](../pricing): no business logic, versioned with the app.

`index.json` lists everything here. It is generated: run `bun run contracts:build` after a change; `bun run contracts:check` (in the release gate) fails when it is stale.

## Layout

```text
packages/contracts/
  index.json                 generated list of every contract and fixture
  evm/<id>/meta.json         what it is, where it is deployed, where the data comes from
  evm/<id>/abi.json          the official ABI, unchanged
  evm/<id>/source/           official source, when a test reads it
  evm/signatures.json        well-known signatures and proxy slots (evm.bytecode.decompile)
  evm/fixtures/              test-only contracts we wrote; never deployed to a public chain
  core/                      snapfzz-contracts: the Rust view of this folder
  scripts/build.ts           index.json and its checks
```

There is no `solana/`, `ton/`, `sui/` or `bitcoin/` folder yet: no code holds a program id, IDL or contract for those chains. Add one when the first API needs it, with the same shape (`solana/<program>/idl.json` and `meta.json`).

## `meta.json`

| Field | Meaning |
|---|---|
| `id` | The folder name. The Rust constant is its upper-case form (`entrypoint-v0.7` → `ENTRYPOINT_V0_7`). |
| `name` | The contract's own name. |
| `kind` | `contract`, `interface`, `predeploy` or `library`. |
| `standard` | The EIP or ERC, or `null`. |
| `version` | The release the ABI and addresses come from. |
| `addresses` | Decimal chain id → EIP-55 address. `"*"` is the deterministic address used on every chain where the contract is deployed; whether a given chain has it is in `addresses_from`. Empty for interfaces. |
| `addresses_from` | Where the addresses come from. |
| `abi_from` | Where `abi.json` comes from; `null` when there is none. |
| `source_url` | The source of the contract. |
| `licence` | The licence of the source (SPDX). |
| `used_by` | API ids that read this folder. |

Extra fields are allowed when code needs them (`permission_flags` in `uniswap-v4-hooks`).

## Contracts

| Folder | What | ABI from | Licence |
|---|---|---|---|
| `multicall3` | Multicall3, `0xcA11…CA11` | compiled from `mds1/multicall3` `src/Multicall3.sol` with solc 0.8.12 | MIT |
| `safe-multisend` | Safe MultiSend 1.4.1 | `@safe-global/safe-deployments` 1.37.68 | LGPL-3.0-only |
| `entrypoint-v0.6`, `entrypoint-v0.7` | ERC-4337 EntryPoint | `@account-abstraction/contracts` 0.6.0, 0.7.0 | GPL-3.0 |
| `erc20`, `erc2612`, `erc721`, `erc1155`, `erc1271`, `erc4626`, `erc1822`, `erc1967` | standard interfaces | `@openzeppelin/contracts` 5.6.1 | MIT |
| `oz-ownable`, `oz-access-control`, `oz-pausable` | OpenZeppelin building blocks | `@openzeppelin/contracts` 5.6.1 | MIT |
| `op-gas-price-oracle` | OP Stack GasPriceOracle predeploy | `contracts-bedrock` ABI snapshot at `op-contracts/v7.0.0` | MIT |
| `scroll-l1-gas-price-oracle` | Scroll L1GasPriceOracle predeploy | compiled from `@scroll-tech/contracts` 4.0.0 with solc 0.8.24 | MIT |
| `arbitrum-node-interface` | Arbitrum NodeInterface (virtual) | `@arbitrum/nitro-contracts` 3.2.0 | BUSL-1.1 |
| `uniswap-v4-hooks` | Uniswap v4 `Hooks.sol` permission flags (no ABI) | source from `@uniswap/v4-core` 1.0.2 | MIT |

## Fixtures

`evm/fixtures/contracts` holds the Solidity and Vyper contracts we wrote for tests: an EIP-1271 wallet, EntryPoint v0.6 and v0.7 doubles, L1 fee oracle and NodeInterface mocks, a storage fixture, the `evm.source.verify` and `evm.storage.diff` contracts, `DocsToken` for the docs and SDK APIs, `VmCounter` (with its compiled artifact) for `evm.vm.execute`, and `LogsEmitter` and `MerkleClaim` for the jobs. `artifacts/` holds compiled output the tests deploy; `build-jobs-contracts.ts` rebuilds it with `forge`. The on-chain tests in `packages/evm/core/tests` build them on a local anvil chain and place the mocks at the real contracts' addresses read from this package.

## Using it

- **Rust:** depend on `snapfzz-contracts`. `snapfzz_contracts::evm::MULTICALL3.everywhere`, `evm::OP_GAS_PRICE_ORACLE.address("10")`, `evm::ENTRYPOINT_V0_7.function("getNonce(address,uint192)")` (signature, selector and JSON fragment). `build.rs` checks every address as EIP-55, parses every ABI and checks `signatures.json` against the ABIs, so a broken file fails the build. In `snapfzz-evm-core`, `abi::contract_function` turns a fragment into an `alloy_json_abi::Function`.
- **TypeScript:** `import abi from '@snapfzz-api/contracts/evm/erc20/abi.json'`, `import index from '@snapfzz-api/contracts/index.json'`.

## Adding a contract

1. Take the ABI from an authoritative source only: the project's published npm package, its verified source compiled with the compiler its pragma pins, or its official ABI snapshot at a tag. Never write an ABI by hand.
2. Create `evm/<id>/abi.json` (unchanged) and `evm/<id>/meta.json` with every field above. Addresses must be EIP-55.
3. Run `bun run contracts:build`, then `cargo test -p snapfzz-contracts`.
4. Use the generated constant from the domain. The domain decides which functions it calls and which chains it serves.
