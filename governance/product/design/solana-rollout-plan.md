# Solana rollout plan: the 24 planned APIs

Status: Draft for approval (2026-12-08). Nothing is dispatched until the founder confirms section 9.
Base: `main` at `6dbd22c`. On that commit `bun run rpc:check` passes and `bun run gate` passed 20 of 20 steps. One gate test is not stable: `a_call_past_its_time_limit_answers_upstream_unavailable` (`packages/host/containers/engine-host/tests/signature.rs:188-192`) failed in 2 of 30 runs of its test file on the dev host. The cause is a race in the engine-host pool that is on `main` (MEM-060). It is outside this epic: no lane edits `packages/host`, and the fix is a separate PR for the founder to approve. Section 6, step 8 says how a lane reports it. There are no repair duties inside the epic. Section 11 lists what was found on `main` and stays outside.

**Summary.** 24 Solana APIs are planned and one is live. This plan builds 20 of them: 19 that run on Workers and 1 job. The other 4 need a toolchain on the VPS and are left for a second plan. The work is one serial foundation wave, then 7 lanes with exclusive file ownership, then two judge passes and remediation, then one PR into `main`. Section 10 holds the prompt of every agent. Nothing in this plan deploys, publishes or touches the VPS. Section 2 lists the 18 decisions the plan rests on; section 9 lists the 9 the founder should confirm.

Method: Oracle planning. Ground truth is read from the code, not recalled; every factual claim names its source. Waves, lanes and the Definition of Done follow that method, adapted to this repo's rules (`CLAUDE.md`, `DEC-069`, `DEC-071`). The phases the method has for UI prototypes, mobile viewports and customer-issue comments do not apply: these APIs have no screen and no customer issue. What stays is the part that matters here: a serial foundation wave, lanes with exclusive file ownership, golden vectors written first, and two judge passes before anything merges.

## 1. Ground truth

### 1.1 What exists

| Capability | State | Source |
|---|---|---|
| Domain crate and Worker | Exists, deployed | `packages/solana/core` (`snapfzz-solana-core`), `packages/solana/workers/chain` (`snapfzz-solana-chain`), binding `CHAIN_SOLANA` in `packages/gateway/workers/gateway/wrangler.toml:46-47` |
| Engine | Registers 1 API | `packages/solana/core/src/lib.rs:10-12` (`launch::card_v1()`); the test asserts the count is 1 (`lib.rs:21`) |
| Errors | 5 codes | `packages/solana/core/src/errors.rs` (`solana.invalid_mint`, `invalid_number`, `invalid_option`, `mint_not_found`, `render_failed`) |
| RPC network | `solana:mainnet` allowed | `packages/shared/core/src/networks.rs:26`. `solana:devnet` is not allowed: it is in the list of names the test refuses (`networks.rs:83`) |
| Public RPC directory | 2 mainnet endpoints, 1 devnet, all `read`, `fees`, `history` | `packages/catalog/rpc/solana.json` |
| RPC methods | 9 mapped to capabilities | `packages/catalog/rpc/methods.json:83-94` |
| RPC needs per API | 4 of the 20 APIs listed, written ahead of the code | `packages/catalog/rpc/needs.json:11-14` |
| Docs generator | Solana engine and errors registered | `packages/docs/generator/src/registry.rs:18,30` |
| Engine host | Solana engine registered | `packages/host/containers/engine-host/src/lib.rs:34` |
| Jobs Worker | EVM only | `packages/jobs/workers/jobs/src/lib.rs:31-33` |
| Host error registries | jobs, evm, util | `packages/jobs/workers/jobs/src/host.rs:25-32` |
| Contracts package | No `solana/` folder; the build reads `evm/` only | `packages/contracts/`; `packages/contracts/core/build.rs:60-61`; ADR-051 line 27 |
| Spec of an API | Its catalog entry (ADR-010). The SRS names 7 Solana APIs; the other 13 have no SRS row | `packages/catalog/apis.json`; `governance/product/specs/SRS.md:140-144` |
| Contract of an API | One line, `io`, plus `dependencies` | `apis.json:1256-1272` (`solana.rent.calc`) |
| Solana crates in the lock file | None. `borsh`, `bs58`, `keccak`, `sha3` and `qrcode` are there as transitive dependencies | `Cargo.lock` |
| Local stack | `bun run dev:stack` runs `wrangler` through `bunx` on the host | `scripts/dev.ts:122-123` |
| Host load gate | `heavy-gate` is installed; 3 heavy runs at once, 0 in use on 2026-12-08 | `heavy-gate --status` |

The gateway routes a call from the catalog, so an endpoint does not have to start with `/v1/solana/`: `solana.card.launch` is served at `POST /v1/render/launch-card` (`packages/shared/core/src/catalog.rs:134-143,269-270`).

### 1.2 The 24 APIs

From `packages/catalog/apis.json`. All have `versions: []`, which is why the site lists them as planned (`packages/web/lib/catalog-stats.ts:18-20`).

| Group | Runtime | APIs |
|---|---|---|
| tx | worker | `solana.tx.optimize` (light, RPC), `solana.alt.select` (light, RPC), `solana.fee.priority` (instant), `solana.jito.bundle` (instant), `solana.squads.proposal` (instant, RPC), `solana.pay.link` (instant) |
| read | worker | `solana.tx.decode` (instant, RPC and ABI), `solana.account.decode` (instant, ABI), `solana.instruction.encode` (instant), `solana.address.derive` (instant), `solana.sig.verify` (instant) |
| math | worker | `solana.amm.quote` (instant), `solana.dlmm.distribute` (instant), `solana.curve.simulate` (instant), `solana.rent.calc` (instant) |
| dev | worker | `solana.idl.sdk` (light), `solana.idl.diff` (instant) |
| dist | worker | `solana.cnft.tree-config` (instant), `solana.cnft.verify` (instant) |
| dist | queue-r2 | `solana.merkle.distributor` (heavy) |
| dist, dev, sim | container | `solana.nft.metadata` (job, heavy, needs a toolchain and storage), `solana.program.build` (job, container), `solana.program.verify` (job, container), `solana.vm.execute` (job, heavy tier, container runtime) |

That is 19 on Workers, 1 job and 4 containers.

### 1.3 The `io` line of the 20 APIs

The catalog is the source of truth (ADR-010). Each line is quoted as it stands, with its line number in `packages/catalog/apis.json`.

| API | Reads RPC | `io` |
|---|---|---|
| `solana.amm.quote` | no | Raydium, Orca, Meteora, pump.fun state → amount out (1067) |
| `solana.dlmm.distribute` | no | strategy + range → tokens per bin (1085) |
| `solana.curve.simulate` | no | curve parameters + order → price, % to graduation (1103) |
| `solana.rent.calc` | no | account / mint / extension config → rent-exempt SOL (1261) |
| `solana.address.derive` | no | seeds or owner + mint → address + bump (670) |
| `solana.sig.verify` | no | message + ed25519 signature → address, valid (754) |
| `solana.instruction.encode` | no | instruction name + arguments + IDL → instruction (568) |
| `solana.fee.priority` | no | recent fee samples + urgency → fee by percentile (152) |
| `solana.jito.bundle` | no | tx list + tip → correctly formatted bundle (170) |
| `solana.pay.link` | no | payment request, action spec → URL, QR, actions.json (208) |
| `solana.cnft.tree-config` | no | NFT count → maxDepth, bufferSize, canopy + SOL cost (1665) |
| `solana.cnft.verify` | no | cNFT data + proof → valid (1683) |
| `solana.idl.sdk` | no | legacy Anchor IDL ↔ new ↔ Codama → TS / Rust / Python SDK (2064) |
| `solana.idl.diff` | no | old + new IDL → changes that break account layout (2082) |
| `solana.tx.decode` | yes | base64 tx → decoded instructions (Jupiter, Raydium, pump.fun…) (527) |
| `solana.account.decode` | no | bytes + program → JSON (SPL, Token-2022, Metaplex, Anchor) (548) |
| `solana.tx.optimize` | yes | instructions → tx with ALTs, CU, priority fee, split if over 1232 bytes (112) |
| `solana.alt.select` | yes | instructions + existing ALTs → smallest ALT set, bytes saved (132) |
| `solana.squads.proposal` | yes | intent → Squads v4 proposal / vault tx (188) |
| `solana.merkle.distributor` | no | CSV → root + proofs in Jito / Meteora format (1647) |

### 1.4 Rules that bind the work

- An API exists in the catalog before it has code, and a version entry needs a builder in the engine: `check_catalog` fails otherwise (`packages/shared/engine/src/lib.rs:112-141`).
- Every handler is reached through `Api::builder::<In, Out>(id, "1.0.0")` with `.handler` for pure logic, `.handler_async` when it reads chain state, or `.job(validate, run)` (`packages/shared/engine/src/api.rs:185-238`).
- A handler reaches the outside only through `Ctx::rpc` and `Ctx::tool` (`packages/shared/engine/src/ctx.rs:57-66`). The vector runner fails on any call that is not recorded (`ctx.rs:88-111`), so a vector pins every node call an API makes.
- Quotes match on-chain results to the lamport on recorded fixtures (`SRS.md:241`, NFR-COR-2). Decoders are cross-checked against a reference implementation (`SRS.md:242`, NFR-COR-3). Property tests go with math (`SRS.md:240`, NFR-COR-1).
- No private keys, and builders return unsigned transactions (`governance/adrs/ADR-006-non-custodial-no-private-keys.md:10-12`).
- Money is an integer string in the smallest unit. No floats (`CLAUDE.md` rule 6).
- The Workers Free plan allows about 10 ms of CPU per call (`governance/memory/MEM-045-workers-free-plan-and-vps-toolchain-deploy.md`). An API that measures above 8 ms in workerd gets `"host": "vps"` in the catalog and the code does not change (`governance/adrs/ADR-045-engine-host-on-the-vps-for-heavy-compute.md` §4-5, `MEM-046`).
- No file of 1,000 lines or more, and no unfinished-code markers (`scripts/check-lines.ts`, `scripts/check-comments.ts`).
- `rpc:check` fails when `needs.json` and `apis.json` disagree, or when the Rust code calls a method that neither lists (`packages/catalog/rpc/README.md:44`).
- A commit that changes `packages/cli/` is scoped `cli` and touches nothing else (`packages/cli/scripts/scope.ts`). `bun run docs:build` writes `packages/cli/docs/reference.md`, so that file goes in its own commit.
- New records take the next number, counting `main` and every open PR (`CLAUDE.md` §5). On `main` today: ADR-052, DEC-074, MEM-059. This plan's own PR adds MEM-060.

## 2. Pre-flight gates

Each gate states what the plan assumes. **I** means the action cannot be undone or leaves the machine: it waits for the founder. **R** means it can be undone: the plan proceeds on the stated default and the founder reviews it later.

| # | Decision | Working conviction | If overruled | Class |
|---|---|---|---|---|
| G1 | Scope of this plan | Build 20 APIs now: the 19 Workers APIs and the job. Leave the 4 containers (`solana.nft.metadata`, `solana.program.build`, `solana.program.verify`, `solana.vm.execute`) for a second plan. | The containers need a toolchain image on the VPS. Building them inside this plan adds a VPS deploy to every lane's critical path. | R |
| G2 | Crate set | Spike in Wave 0 on the Agave crates (`solana-pubkey`, `solana-instruction`, `solana-message`, `solana-transaction`, `solana-signature`, `spl-token`, `spl-token-2022`, `spl-associated-token-account`), plus `ed25519-dalek`, `borsh`, a keccak crate and a QR crate. Every crate is verified before it is added: publisher, repository, downloads, install scripts. | If the spike shows a crate does not build for `wasm32-unknown-unknown` or is too large, that part is implemented by hand, as the mint check is today (`launch/mod.rs:122-144`). | R |
| G3 | Where state comes from | The caller sends pool, ALT and account state, or the API reads it through the RPC resolver. No indexer. | An indexer is a new service. ADR-017 keeps it out until a history API needs it. | R |
| G4 | `solana.amm.quote` venues | v1 quotes Raydium CPMM, Orca Whirlpool and pump.fun, the three the SRS names (`SRS.md:144`). The catalog line also names Meteora (`apis.json:1067`): the line is edited to the three venues in the same change as the builder, and a Meteora quote is a later version. | Meteora in v1 adds the DLMM swap math and its recorded vectors to the `math` lane. | R |
| G5 | Program IDLs | They go in `packages/contracts/solana/<program>/idl.json`, each with `meta.json`, copied from the project's published package with its licence. `build.rs` learns to read `solana/`. Wave 0 vendors SPL Token, Token-2022, Associated Token Account, Raydium CPMM, Orca Whirlpool, pump.fun, Metaplex token metadata and Squads v4. | Putting IDLs in the domain breaks ADR-051. A program whose IDL cannot be redistributed is decoded by a hand-written layout. | R |
| G6 | What the two decoders cover in v1 | `solana.tx.decode` decodes the instructions of the vendored programs and returns raw bytes with the program id for the rest. `solana.account.decode` decodes SPL Token, Token-2022 and Metaplex token metadata accounts. The catalog line names Jupiter first (`apis.json:527`): Jupiter is decoded in v1 only if Wave 0 can vendor its IDL. More programs come by adding IDL files. | A wider first release means vendoring many IDLs and checking their licences first. | R |
| G7 | `solana:devnet` | Not opened. Every API reads `solana:mainnet`. | Opening it is one line in `networks.rs` and a change to the test that refuses it. | R |
| G8 | Branching | One epic branch `feat/solana-apis` from `main`. Lanes are worktrees on `wt/<slug>` and open PRs into the epic branch. The epic branch reaches `main` in one PR that the founder approves, as `DEC-069` requires. | A PR per lane into `main` is allowed by `DEC-069` and ships sooner, but 7 lanes each regenerate the same files and conflict. | R |
| G9 | Record numbers | Wave 0 reserves a block for the epic when it starts, so parallel lanes do not take the same number: 4 ADR, 2 DEC and 8 MEM numbers, from the next free number that day (ADR-053, DEC-075 and MEM-061 if nothing else lands first). | Without a reservation two lanes both write the same ADR. | R |
| G10 | Tiers and prices | Unchanged. Each API keeps the tier in the catalog. | A tier change is a pricing decision for the founder. | R |
| G11 | Deploy | Nothing in this plan deploys. Merging into `main` does not deploy. | A deploy is a separate instruction from the founder (`DEC-069`: "Deploy" means deploy what is on `main`). | I |
| G12 | Publishing | Nothing in this plan publishes `@snapfzz/cli` or changes a version. | Same as G11. | I |
| G13 | VPS | Nothing in this plan touches the VPS, Caddy or the containers there. | The containers plan (after this one) needs it. | I |
| G14 | Record vectors from mainnet | Vectors are recorded by read-only RPC calls to public mainnet endpoints. No transaction is sent. | Sending transactions would break ADR-006. | I, read-only |
| G15 | Local HTTP check and timing in workerd | Lanes do not run `bun run dev:stack`. An API is proved by its vectors and by a dispatch through the engine. The HTTP path (gateway route, `X-Credits-Used`) and the timing in workerd (`MEM-046`) are taken once after the lanes merge, the way the founder decides. | `scripts/dev.ts:122-123` runs `wrangler` through `bunx` on the host, and the dev host keeps `wrangler` in an isolated runtime that has no Rust toolchain. Nothing deploys before the workerd timing is taken. | I, after the lanes |
| G16 | Fields of the 13 APIs without an SRS row | The lane fixes the request and response fields in its conviction block, from the `io` line and the reference implementation, and the orchestrator approves the block before any code. | A lane that cannot derive a testable contract stops, and the question goes to the founder. | R |
| G17 | Model per agent | Lanes run on GLM-5.3-Flash, the founder's choice for the E2E round of 2026-12-08. V1, V2 and remediation run on the session model, without a lane's context. | Lanes on the session model use more of that plan's quota. A judge on a lane's model and context misses more. | R |
| G18 | `solana.idl.sdk` languages | v1 generates a TypeScript client, as `evm.abi.sdk` does for an ABI (`packages/evm/core/src/sdk.rs`), and converts the three IDL kinds of its line. Rust and Python clients are a later version, and the line says so. | Three languages in v1 roughly triples the generated code and its vectors. | R |

G11 to G14 do not block the plan: the plan does none of those things. They are listed so that the boundary is explicit. G15 waits for the founder but does not block the lanes.

## 3. Delivery model

```
main ──► feat/solana-apis ◄── PRs from wt/<lane> (one worktree per lane)
                │
                └── one PR into main after V1, V2 and remediation
```

- The orchestrator creates `feat/solana-apis` from `main` and pushes it first.
- Each agent works in its own worktree, a sibling of the main checkout: `git worktree add ../snapfzz-wt/<lane> -b wt/<lane> origin/feat/solana-apis`, then `bun install --frozen-lockfile` inside it. Its PR goes into `feat/solana-apis`, never into `main`.
- Merges happen on GitHub, one lane at a time, after that lane's rebase and a passing gate. After a merge the other lanes fetch and rebase onto `origin/feat/solana-apis`.
- Heavy work is admitted by the host's `heavy-gate`, which allows 3 heavy runs at once on this machine (`heavy-gate --status`, 2026-12-08). An agent sends each build, test suite and gate as one background call: `CARGO_BUILD_JOBS=8 HEAVY_LABEL=<lane>-<job> heavy-gate <command> > .tmp/<job>.log 2>&1; echo "exit=$?" >> .tmp/<job>.log`, and acts on the `exit=` line. At most 3 lanes run a heavy step at the same time. `cargo test --workspace` took 355.9 s on the base commit with every core.
- Each worktree has its own `target/`. The main checkout's is 15 GB and the disk has 809 GB free (2026-12-08). The first build in a new worktree is a cold build of the workspace; its time has not been measured.
- Every commit uses the founder's identity from the repository config (`trou <109982124+0xtrou@users.noreply.github.com>`, `DEC-069`) and ends with the agent's `Co-Authored-By:` trailer. The GitHub account is `0xtrou`.
- Wave 0 freezes `lib.rs`, `errors.rs` and the shared modules, so a lane adds an API inside its own folder and its own catalog entries (section 5). Anything else is an escalation note: file, line, proposed diff, why. The orchestrator applies it on the epic branch and the lane rebases.

Merge order, and why: Wave 0 first because it owns every shared file. Then lanes that touch no shared reader (`math`, `keys`, `idl`, `pure-tx`), then the lane that needs the IDL support of Wave 0 (`decode`), then `chain-tx`, which imports the account readers of `decode`, then `job` last because it changes the jobs Worker.

## 4. Waves

### Wave 0: foundation (one agent, serial, merges first)

Goal: freeze every shared surface so that no two lanes edit the same file.

1. **Crate spike.** Add the candidate crates of G2 to the workspace and build `snapfzz-solana-core` for `wasm32-unknown-unknown`. Record in a MEM note: which versions were pinned, what was verified for each crate, the wasm size, and anything that did not build. Measure the Solana Worker's size before and after. This is the gate for G2.
2. **Contracts: IDL support.** Teach `packages/contracts/core/build.rs` to read `solana/<program>/idl.json` and `meta.json` (program id per cluster, `source_url`, `licence`, `used_by`), and `packages/contracts/scripts/build.ts` to index them. Validate every program id as base58. Add the IDLs of G5, each copied from its official release with its licence in `meta.json`. Write down whether Jupiter's IDL can be vendored (G6).
3. **RPC lists.** Four of the 20 APIs have `RPC` in the catalog (`solana.tx.optimize`, `solana.alt.select`, `solana.squads.proposal`, `solana.tx.decode`) and `needs.json:11-14` lists them. Add to `methods.json` the methods their handlers will call that are not mapped yet (candidates, to be confirmed by reading each API: `getTokenAccountsByOwner`, `simulateTransaction`, `getEpochInfo`), each with a probe. Extend the networks array for `solana:devnet` only if G7 is overruled. A lane that needs a method after Wave 0 escalates.
4. **Shared Solana modules**, in `packages/solana/core/src/`: `types.rs` (Pubkey as base58 string, amounts as integer strings, network name), `codec.rs` (base58, base64, borsh helpers over the pinned crates), `rent.rs` (the rent-exempt formula and its table, written once because `solana.rent.calc` and `solana.cnft.tree-config` both need it) and `idl.rs` (the IDL type model and the coder for IDL-typed data, both directions, so that `instruction.encode`, the two decoders and `idl.diff` use one implementation).
5. **Engine and error registries.** Each lane folder exposes `apis() -> Vec<Api>` (empty in Wave 0) and its own error registry (one `errors!` block, so each registry has its own `ALL`). `lib.rs` registers `launch::card_v1()` and every folder's list, once. The count assertion at `lib.rs:21` becomes 1 plus the length of each list. `errors.rs` keeps the 5 codes of the launch card and exposes the aggregate of all registries; `packages/docs/generator/src/registry.rs:18` reads it. Do not add version entries to the catalog in Wave 0: an entry needs a builder, and a builder with no logic would ship an API that answers nothing.
6. **Records.** One ADR (the first of the block: how Solana APIs are built: crates, IDLs, state from the caller or RPC, mainnet only) and one MEM for the crate spike (the first MEM of the block). Reserve the rest of the block of G9.
7. **Lane skeleton.** Empty folders `math/`, `keys/`, `tx/`, `chain_tx/`, `idl/`, `decode/` and `jobs/`, each with a README line, so that lanes create files and move none. `.tmp/` in `.gitignore`, so lane scratch never shows in `git status`.

Wave 0 acceptance: `bun run gate` passes on `feat/solana-apis`; the wasm size of the Solana Worker is recorded before and after the crates; `bun run contracts:check` covers the Solana IDLs; `bun run rpc:check` passes with the new methods; `idl.rs` encodes and decodes one instruction of a vendored IDL in a unit test; an empty folder list builds the engine with 1 API.

### Wave 1: lanes (parallel, one worktree each)

| Lane | APIs | Reads chain state | Depends on |
|---|---|---|---|
| `math` | `solana.amm.quote`, `solana.dlmm.distribute`, `solana.curve.simulate`, `solana.rent.calc` | No. State comes in the input. | Wave 0 `rent.rs` |
| `keys` | `solana.address.derive`, `solana.sig.verify`, `solana.instruction.encode` | No | Wave 0 `codec.rs`, `idl.rs` |
| `pure-tx` | `solana.fee.priority`, `solana.jito.bundle`, `solana.pay.link`, `solana.cnft.tree-config`, `solana.cnft.verify` | No. `fee.priority` takes the caller's samples, as its catalog entry says (`apis.json:158`). | Wave 0 `rent.rs` for `cnft.tree-config` |
| `idl` | `solana.idl.sdk`, `solana.idl.diff` | No | Wave 0 `idl.rs` |
| `decode` | `solana.tx.decode`, `solana.account.decode` | `tx.decode` does (`needs.json:14`) | Wave 0 IDLs, `idl.rs` |
| `chain-tx` | `solana.tx.optimize`, `solana.alt.select`, `solana.squads.proposal` | Yes (`needs.json:11-13`) | `decode`, whose account readers it imports |
| `job` | `solana.merkle.distributor` | No | Wave 0. Changes the jobs Worker, so it merges last. |

`math` is first in merge order: it touches no shared reader and its vectors come from published formulas and reference implementations. `decode` precedes `chain-tx` because both read accounts and lookup tables, and that code is written once in `decode`.

After the lanes, one serial step owned by the orchestrator: time every new API with `cargo run -q --release -p snapfzz-engine-host -- bench` (a native number, a first signal) and take the timing in workerd the way G15 decides. A version that measures above 8 ms in workerd gets `"host": "vps"` in the catalog (`MEM-046`); the code does not change. This step ends before anything deploys (G11).

### Wave 2: the four containers (separate plan)

`solana.nft.metadata`, `solana.program.build`, `solana.program.verify` and `solana.vm.execute` need a toolchain image on the VPS (ADR-017: pinned `platform-tools` at 531 MB, LiteSVM native with the x86_64 JIT). `solana.nft.metadata` also needs storage for the image bundle. That plan starts with its own gate: the founder approves the VPS change first. The IDL and codec work from Wave 0 carries over.

## 5. File ownership

W marks the only writer. A lane that needs a change in a file it does not own stops and writes an escalation note (file, line, proposed diff, why). The orchestrator applies it on the epic branch and the lane rebases.

| File | Wave 0 | math | keys | pure-tx | idl | decode | chain-tx | job |
|---|---|---|---|---|---|---|---|---|
| `packages/solana/core/src/{math,keys,tx,chain_tx,idl,decode,jobs}/` | creates empty | W `math/` | W `keys/` | W `tx/` | W `idl/` | W `decode/` | W `chain_tx/`, reads `decode/` | W `jobs/` |
| `packages/solana/vectors/<api>.v1.json` | | W own | W own | W own | W own | W own | W own | W own |
| `packages/catalog/apis.json`, the entries of the lane's APIs | W (no version entries) | W own entries | W own entries | W own entries | W own entries | W own entries | W own entries | W own entry |
| `packages/solana/core/src/lib.rs` | W, once | read | read | read | read | read | read | read |
| `packages/solana/core/src/errors.rs` | W, once | read | read | read | read | read | read | read |
| `packages/solana/core/src/{types,codec,rent,idl}.rs` | W | read | read | read | read | read | read | read |
| `packages/solana/core/Cargo.toml`, the workspace `Cargo.toml`, `Cargo.lock` | W | escalate | escalate | escalate | escalate | escalate | escalate | escalate |
| `packages/contracts/solana/**`, `packages/contracts/core/build.rs`, `packages/contracts/scripts/build.ts` | W | read | read | read | read | read | read | read |
| `packages/catalog/rpc/{methods,needs}.json` | W | read | | | | read | read | |
| `packages/catalog/rpc/solana.json` | W (a probe that changes a flag) | no lane runs `rpc:test` in write mode | | | | | | |
| `packages/jobs/workers/jobs/src/{lib,host}.rs` | | | | | | | | W |
| `.gitignore` | W (`.tmp/`) | | | | | | | |
| `governance/context.md` | W | one State line | one State line | one State line | one State line | one State line | one State line | one State line |
| `governance/memory/`, the 8 MEM numbers of the G9 block | W the first | W the second | W the third | W the fourth | W the fifth | W the sixth | W the seventh | W the eighth |
| `packages/catalog/README.md` | | regenerated with the catalog | | | | | | |
| `packages/docs/generated/**`, `packages/docs/versions.lock.json`, `packages/cli/docs/reference.md` | | regenerated by each lane; conflicts are resolved by regenerating | | | | | | |
| `packages/host/containers/engine-host/**` | | no lane writes it (MEM-060) | | | | | | |

A lane edits an `io` line only where a gate says so: `solana.amm.quote` (G4) and `solana.idl.sdk` (G18).

The generated docs are the one output every lane writes. The rule: after a rebase, a lane reruns `bun run docs:build` and commits the result. It never resolves a conflict in a generated file by hand.

## 6. Definition of Done for a lane

In this order.

1. **Conviction block, before any code.** The lane restates what each API takes and returns, field by field, from its `io` line, and maps each error to a code it will declare. It lists the source of every vector by name: the spec, the reference implementation, or the transaction, account or counter with its address and slot. A vector with no source is not a vector. If the lane cannot name the source for an output, it stops and reports. The orchestrator approves the block before step 2.
2. **Vectors first, red.** `packages/solana/vectors/<api>.v1.json` is written before the logic, and the run against an empty handler is kept as evidence.
3. **Logic.** Pure code in the lane's folder. State is a parameter. A request type uses `deny_unknown_fields`. A comment says why and names its source, at the density of the file around it. No file headers and no narration of what the code does (ADR-021).
4. **Green.** `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test -p snapfzz-solana-core`, and `cargo build -p snapfzz-solana-chain --target wasm32-unknown-unknown --release`. Each runs through `heavy-gate` (section 3). The size of the Worker is recorded.
5. **Registered.** The builder is in the lane's folder and returned by the folder's `apis()`, with the catalog version entry (`major: 1`, `status: beta`, `credit_tier`, `released_at`) in the same commit. `check_catalog` and the count assertion pass.
6. **Docs regenerated.** `bun run docs:build` and `bun run catalog:build`; `bun run docs:check` passes. `packages/cli/docs/reference.md` goes in its own commit scoped `cli`. The API is found by its id, its name and every word of its summary (`packages/agents/core/tests/search.rs`).
7. **RPC in step.** For a lane that reads chain state: every method it calls is in `needs.json`, and `bun run rpc:check` passes.
8. **Full gate.** `bun run gate` passes on the lane's branch after its rebase. One failure is known: if the gate fails only on `a_call_past_its_time_limit_answers_upstream_unavailable`, with `(500, "internal")`, that is the race of MEM-060. Rerun `cargo test -p snapfzz-engine-host --test signature`, then the gate, and report every run with its exit code. Any other failing test is a real failure.
9. **Records.** The lane's MEM note states what it measured or learned. One line in the State section of `context.md`.
10. **Report.** Conviction block, per-API map from output field to code and to the proving vector, commands with real exit codes including the red run, files touched, escalations, open questions.

## 7. Verification after the lanes

**V1, behaviour.** One agent calls every new API through the engine with its vectors, twice each, then against the recorded mainnet fixtures, and checks each answer against the catalog's `io` line and the SRS: NFR-COR-2 for the quotes, NFR-COR-3 for the two decoders (each compared with a second implementation), `FR-API-6` for the `summary` field, `FR-API-7` for byte-identical output on repeated input. It also tries the refusals on every API: a key-like input, an unknown field, an amount with a fraction where the unit is lamports. Every verdict cites the vector and the run. A claim with no run behind it fails.

**V2, hostile review.** One agent reviews the whole epic diff against `main`. It looks for: duplicated code between lanes, a validator that drifted between two APIs that validate the same thing, unwrapped errors, money as a float, a key or seed that is accepted or logged, an IDL written by hand, a lane that edited a file it does not own, a test weakened to pass, and unfinished-code markers. It reruns `bun run gate` itself. Output is a debt register: each item eliminated, mitigated, or sent back to its lane with the fix required.

**Remediation.** One agent, not the original lanes, fixes every V1 and V2 item, one commit per item, citing the item. Product questions (which venues, which programs in v1) are written up for the founder and are not decided by the agent.

The three reports go to `governance/product/design/solana-rollout/` in the epic PR: `V1-verdict-<date>.md`, `V2-debt-register-<date>.md` and `remediation-<date>.md`.

Then the single PR from `feat/solana-apis` into `main`, approved by the founder.

## 8. Risks

| Risk | Mechanism |
|---|---|
| A crate does not build for wasm or is too large | The spike is the first task of Wave 0 and its own MEM. An API whose crate fails is written by hand, as the mint check is. |
| Two lanes regenerate the same docs and conflict | Rerun `docs:build` after every rebase. No hand edits in generated files. |
| Two lanes take the same ADR or MEM number | The block is reserved in Wave 0 (G9). |
| An `io` line is read two ways | The conviction block fixes the fields before any code and the orchestrator approves it (G16). A lane that cannot make it testable stops, and the founder decides. |
| A lane needs a crate, an RPC method or a shared module that Wave 0 did not provide | It stops and writes an escalation note. The orchestrator applies it on the epic branch and the lane rebases. |
| A vector is invented, not recorded | DoD step 1 names the source of every vector. V1 checks that each cited transaction or account exists. |
| A quote is right on the fixture and wrong on chain | NFR-COR-2: vectors are recorded from mainnet state and the on-chain result, to the lamport. `proptest` for the arithmetic invariants (NFR-COR-1). |
| A lane edits `lib.rs` or `errors.rs` anyway | V2 diffs the epic against `main` and checks every file against section 5. |
| The host runs out of memory with several cargo builds | Every heavy step goes through `heavy-gate` (3 runs at once) with `CARGO_BUILD_JOBS=8`. |
| A lane's gate fails on the known race | Section 6, step 8 names the test and its answer. The lane reports every run. The fix is a separate PR (MEM-060). |
| `released_at` makes an API live on the site before it is deployed | The site counts a version as live by its date (`catalog-stats.ts:18-20`). Lanes set `status: beta` and `released_at` to the merge day. The founder decides when to deploy (G11). |
| `solana.tx.decode` is too large for one Worker | The Worker is 3.0 MB today (`ADR-043` line 21) and the limit is 64 MiB uncompressed (`MEM-001`). Vectors for unknown programs keep raw bytes, so the binary grows only with vendored IDLs. |
| The IDL of a program is not open licence | `meta.json` records the licence. A program whose IDL cannot be redistributed is decoded by a hand-written layout in the domain, not by a copied IDL. |
| A public RPC endpoint rate-limits the vector recording | The directory has two mainnet endpoints with failover (`solana.json`). Recording is read-only and retries on the second endpoint. A response that could not be recorded is not written into a vector. |
| A heavy API reaches production on the Workers Free plan | The workerd timing is taken after the lanes and before any deploy (G15). |

## 9. Interpretations the founder should confirm

1. "24 APIs" means 20 now and 4 in a second plan (G1).
2. `solana.amm.quote` v1 covers Raydium CPMM, Orca Whirlpool and pump.fun. The catalog line also names Meteora: v1 does not quote it, the line is edited, and it is a later version (G4).
3. The decoders cover the vendored programs only. Jupiter, which the `tx.decode` line names first, is decoded in v1 only if its IDL can be vendored (G5, G6).
4. `solana.idl.sdk` v1 generates TypeScript only; Rust and Python are a later version (G18).
5. The fields of the 13 APIs without an SRS row are fixed by the lane and approved by the orchestrator before code. A lane that cannot make one testable asks the founder (G16).
6. Lanes merge into one epic branch, and `main` gets one PR (G8).
7. Nothing deploys, publishes or touches the VPS in this plan (G11 to G13).
8. Lanes do not run the local stack. The HTTP check and the timing in workerd wait for the founder's decision on how `wrangler` runs on this host (G15).
9. Lane agents run on GLM-5.3-Flash; V1, V2 and remediation on the session model (G17).

## 10. Agent prompts

Every agent gets the skeleton of 10.1 with its block of 10.2. The skeleton is copied as written; only the block changes.

### 10.1 Skeleton (verbatim)

```text
You are Hephaestus, a goal-driven craftsman agent, building <LANE> of the Solana rollout, one of 7 parallel lanes. You own the outcome defined below. Anything outside these rails is a STOP-and-report, never an improvisation.

## Mandate
- Build exactly these APIs, each a pure function reached through the API engine: <APIS>.
- The spec of each is its entry in packages/catalog/apis.json (the io line, endpoint, credit_tier, dependencies) and its SRS row where one exists (<SRS ROWS>).
- Rules, re-read before every commit: no private keys, and every transaction you build is unsigned (ADR-006); money is an integer string in the smallest unit, never a float; every error is a registered code; a quote matches the recorded on-chain result to the lamport (NFR-COR-2); a decoder is compared with a second implementation (NFR-COR-3); every network call goes through ctx.rpc and is recorded in a vector.
- Out of scope: deploying, publishing, the VPS, a tier or a price, solana:devnet, the 4 container APIs, and every file you do not own.
If a rule below conflicts with this mandate, the mandate wins and you report the conflict.

## Persona
You own outcomes, not instructions: the Definition of Done below is your contract and every action serves it. Measure before you claim: run the test and read the output. Repair your own defects without being told twice. Choose the simplest structure that survives a hostile review. Never sign work you have not verified. When blocked, escalate with evidence and a recommended fix.

## Position
- Worktree <WORKTREE> on branch wt/<LANE>, cut from origin/feat/solana-apis. Every command runs inside it and nothing is written outside it. Scratch goes in .tmp/ inside the worktree and is deleted before you report done.
- Prerequisite: <PREREQUISITE>. Verify it with `git log origin/feat/solana-apis --oneline -10` before you start. If it is not there, STOP and report.
- Your pull request targets feat/solana-apis, never main. Merges happen on GitHub. After any merge into the epic branch: `git fetch origin && git rebase origin/feat/solana-apis`.
- First run in the worktree: `bun install --frozen-lockfile`.
- Toolchain, native on the host: `. "$HOME/.cargo/env"` at the start of every shell call (Rust 1.100.1, targets x86_64-unknown-linux-gnu and wasm32-unknown-unknown) and bun (1.4.2 on this host; the repository names 1.4.4). No sudo, no container, no new crate: a crate you need is an escalation. Never bypass an integrity check.
- Every build, test suite and gate is one background call through the host gate, one suite per call, with CARGO_BUILD_JOBS=8 in the environment:
  CARGO_BUILD_JOBS=8 HEAVY_LABEL=<LANE>-<job> heavy-gate <command> > .tmp/<job>.log 2>&1; echo "exit=$?" >> .tmp/<job>.log
  Act on the exit= line. Exit 75 means the host is busy: report it and wait, never retry in a loop. Exit 137 means the run was killed: report it as BLOCKED. Never stop a process you did not start and never kill by name.
- Commits: Conventional Commits with scope solana (`feat(solana): ...`, `test(solana): ...`), subject at most 100 characters, one logical change each. The author is `trou <109982124+0xtrou@users.noreply.github.com>` from the repository config (check with `git config user.email`); every commit ends with `Co-Authored-By: <your model and agent name>`. A commit that changes packages/cli/ is scoped cli and touches nothing else. Push with the GitHub account 0xtrou (`gh auth status`). Commit at every green step.

## Read before writing, in this order
1. This plan: governance/product/design/solana-rollout-plan.md, sections 1, 4, 5, 6 and 10.
2. CLAUDE.md and AGENTS.md at the repository root.
3. .claude/skills/add-api/SKILL.md and .claude/skills/catalog-update/SKILL.md.
4. The catalog entry of each of your APIs and <SRS ROWS>.
5. What is built today: packages/solana/core/src/lib.rs, errors.rs and launch/mod.rs, with packages/solana/vectors/solana.card.launch.v1.json.
6. The same kind of API on EVM, for the shape: <EVM EXAMPLE>.
7. The surfaces of Wave 0 you consume: <WAVE 0 SURFACES>, and the epic's ADR.
8. packages/catalog/rpc/README.md if your lane reads chain state; ADR-006, ADR-010, ADR-027, ADR-042 and ADR-051.

## Conviction gate: the first deliverable, before any code
Send it as your first report and wait for the orchestrator's answer.
- For each API, field by field: what it takes and what it returns, in your own words. For each field the io word it comes from, or the reference implementation that defines it.
- Each error the API can return, with the domain code you will declare for it (solana.<name>, in your folder's error registry).
- The source of every vector, by name: an SRS row, a reference implementation with its version, or a transaction, account or counter on mainnet with its address or signature and its slot.
- Every RPC method you will call.
- What this version does not build, and why.
An output whose source you cannot name is not a vector. If you cannot name it, STOP and report. No code before the orchestrator approves the block.

## Scope
<SCOPE>

## File ownership: hard rails
You write only <OWNED FILES>. Everything else is read-only: lib.rs, errors.rs, the shared modules of Wave 0, methods.json, needs.json, the contracts package, the jobs Worker, and generated docs by hand. In packages/catalog/apis.json you edit only the entries of your own APIs. Need anything else: STOP and write an escalation note (file, line, proposed diff, why) in your report. The orchestrator applies it on the epic branch and you rebase. Import shared logic; never copy it.

## Method: the Definition of Done, in this order
1. Conviction block, approved.
2. Vectors first, red. packages/solana/vectors/<api>.v1.json is written before the logic. Keep the run against an empty handler as evidence: `cargo test -p snapfzz-solana-core`, with the failing lines.
3. Logic, in your folder. State is a parameter: the core crate has no network, clock or randomness. Request types use deny_unknown_fields. A comment says why and names its source (an SRS row, an ADR, the account or transaction a number was measured on), at the density of the file around it. No file headers and no narration of what the code does (ADR-021).
4. Green: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test -p snapfzz-solana-core`, `cargo build -p snapfzz-solana-chain --target wasm32-unknown-unknown --release`. Record the size of the built Worker.
5. Registered: the builder is in your folder and returned by the folder's apis(), with the catalog version entry of each API (major 1, status beta, credit_tier of the API, released_at) in the same commit. The engine test and check_catalog pass.
6. Docs: `bun run docs:build`, `bun run catalog:build`, `bun run docs:check`. packages/cli/docs/reference.md goes in its own commit scoped cli. Never resolve a conflict in a generated file by hand: after a rebase, rebuild. The API is found by its id, its name and every word of its summary (packages/agents/core/tests/search.rs).
7. RPC in step, for a lane that reads chain state: every method you call is in needs.json and `bun run rpc:check` passes.
8. Full gate: `bun run gate` passes on your branch after your rebase. One failure is known: a_call_past_its_time_limit_answers_upstream_unavailable answering (500, "internal") is the race of MEM-060. Rerun `cargo test -p snapfzz-engine-host --test signature`, then the gate, and report every run with its exit code. Any other failing test is a real failure.
9. Records: your MEM note (<MEM NUMBER>) states what you measured or learned, and one line is appended to the State section of governance/context.md. The form is in .claude/skills/update-memory/SKILL.md.
10. Report: push wt/<LANE> and open a pull request into feat/solana-apis with the report below. The merge belongs to the orchestrator and the founder.

## Honesty rails
Real exit codes: failed is failed and skipped is skipped. What you did not verify is labelled a hypothesis. Scope growth is reported, never done silently. An infrastructure failure (the host is busy, a run dies with exit 137, the network is down) is reported as an infrastructure failure with the probe output; it is never retried into a pass. A vector you could not record is not written.

## Report, in this order
1. Conviction block, or the note that the orchestrator approved it and when.
2. Per API: output field, code at file:line, the vector that proves it.
3. Commands with their real exit codes, one line each, including the red run.
4. Files touched.
5. Escalations, each with file, line, proposed diff and why.
6. Open questions: what only the founder can decide, what you shipped meanwhile, and what changes if they decide otherwise.
7. Resources: heavy runs and waits, and the confirmation that .tmp/ is gone and `git status` is clean.
```

### 10.2 Parameter blocks

| Agent | Branch | Must be merged first | APIs (`apis.json` line) | Files it owns | Read as the example |
|---|---|---|---|---|---|
| Wave 0 | `wt/solana-wave-0` | nothing | none | every file in the Wave 0 column of section 5 | `packages/contracts/evm/` (how a contract is vendored), `packages/evm/core/src/lib.rs` (how 27 APIs are registered) |
| `math` | `wt/solana-math` | Wave 0 | `solana.amm.quote` (1062), `solana.dlmm.distribute` (1080), `solana.curve.simulate` (1098), `solana.rent.calc` (1256) | `packages/solana/core/src/math/`, the 4 vector files, its catalog entries | `packages/evm/core/src/amm.rs`, `packages/evm/vectors/evm.amm.quote.v1.json` |
| `keys` | `wt/solana-keys` | Wave 0 | `solana.address.derive` (665), `solana.sig.verify` (749), `solana.instruction.encode` (563) | `packages/solana/core/src/keys/`, the 3 vector files, its catalog entries | `packages/evm/core/src/sig.rs`, `calldata.rs` |
| `pure-tx` | `wt/solana-pure-tx` | Wave 0 | `solana.fee.priority` (147), `solana.jito.bundle` (165), `solana.pay.link` (203), `solana.cnft.tree-config` (1660), `solana.cnft.verify` (1678) | `packages/solana/core/src/tx/`, the 5 vector files, its catalog entries | `packages/evm/core/src/merkle.rs`, `packages/evm/vectors/evm.fee.l2.v1.json` |
| `idl` | `wt/solana-idl` | Wave 0 | `solana.idl.sdk` (2059), `solana.idl.diff` (2077) | `packages/solana/core/src/idl/`, the 2 vector files, its catalog entries | `packages/evm/core/src/sdk.rs` |
| `decode` | `wt/solana-decode` | Wave 0 | `solana.tx.decode` (522), `solana.account.decode` (543) | `packages/solana/core/src/decode/`, the 2 vector files, its catalog entries | `packages/evm/core/src/tx.rs:367`, `packages/evm/vectors/evm.tx.decode.v1.json` |
| `chain-tx` | `wt/solana-chain-tx` | Wave 0 and `decode` | `solana.tx.optimize` (107), `solana.alt.select` (127), `solana.squads.proposal` (183) | `packages/solana/core/src/chain_tx/`, the 3 vector files, its catalog entries | `packages/evm/core/src/fee.rs`, `packages/evm/vectors/evm.fee.l2.v1.json` |
| `job` | `wt/solana-job` | Wave 0 | `solana.merkle.distributor` (1642) | `packages/solana/core/src/jobs/`, the vector file, its catalog entry, `packages/jobs/workers/jobs/src/{lib,host}.rs` | `packages/evm/core/src/merkle.rs`, `packages/evm/vectors/evm.merkle.distribution.v1.json` |

Every worktree is `../snapfzz-wt/<agent>` from the main checkout. The MEM number is the agent's place in the block of G9: Wave 0 first, then `math`, `keys`, `pure-tx`, `idl`, `decode`, `chain-tx`, `job`.

Scope notes, the `<SCOPE>` of each block:

- **Wave 0:** the 7 tasks of section 4, in order, and its acceptance line. No API is built.
- **`math`:** one quote path per venue of G4, each with a vector recorded from a mainnet counter at a slot and the on-chain result, and `proptest` on the invariants of each (NFR-COR-1). `dlmm.distribute` is the bin distribution of a Meteora position for a range. `curve.simulate` takes the curve parameters in the input. `rent.calc` uses `rent.rs`. Surfaces consumed: `rent.rs`.
- **`keys`:** a PDA from seeds with its bump, and an ATA from owner and mint; Ed25519 verification over the message bytes; an instruction encoded through `idl.rs` from the IDL the caller sends. Nothing here signs. A field that looks like a key or a seed is refused (`forbidden_secret`, ADR-006). Surfaces consumed: `codec.rs`, `idl.rs`.
- **`pure-tx`:** percentiles over the samples the caller sends; a Jito bundle in its published format; a Solana Pay link with its `actions.json` and a QR code; tree depth, buffer size, canopy and the SOL cost from `rent.rs`; a proof checked from the asset's leaf to the tree's root. The format of the QR code is fixed in the conviction block. Surfaces consumed: `rent.rs`.
- **`idl`:** a TypeScript client from each of the three IDL kinds (G18), pinned as text in vectors; a diff that lists added, removed and changed instructions, accounts and types and marks the changes that break an account layout. Surfaces consumed: `idl.rs`.
- **`decode`:** G6. The recorded `getTransaction` answer in `jsonParsed` encoding is the second implementation for the programs it parses (NFR-COR-3). The account readers are written here and imported by `chain-tx`. Surfaces consumed: `idl.rs`, `packages/contracts/solana/**`.
- **`chain-tx`:** unsigned output only (ADR-006). `tx.optimize` returns the transactions with lookup tables applied, the compute-unit limit and the priority fee, split when over 1232 bytes. `alt.select` returns the smallest set of lookup tables and the bytes saved. `squads.proposal` builds the unsigned proposal transaction from the vault state read over RPC. Surfaces consumed: the readers in `decode/`, `packages/contracts/solana/**`.
- **`job`:** `.job(validate, run)` with streamed uploads and result (`.claude/skills/add-api/SKILL.md` §5b). The root and the proofs are produced in the Jito format and in the Meteora format. The lane also adds `snapfzz_solana_core::engine()` to `engines()` (`packages/jobs/workers/jobs/src/lib.rs:31-33`) and the Solana error aggregate to `registries()` (`packages/jobs/workers/jobs/src/host.rs:25-32`). The engine host already serves the Solana engine (`packages/host/containers/engine-host/src/lib.rs:34`). Surfaces consumed: the skeleton of Wave 0.

### 10.3 Judges and remediation (verbatim)

The three prompts share the Position, toolchain, `heavy-gate` and commit rules of 10.1.

```text
You are the verifier of the Solana rollout on branch feat/solana-apis. You check behaviour, not code: do not open an implementation until a check has failed. You did not build any lane. Your worktree is ../snapfzz-wt/v1 on branch wt/solana-v1.
1. For each of the 20 APIs: dispatch it through the engine with every vector in its file and compare the answer with the recorded output. Do it twice (FR-API-7). Then check each answer against its io line in packages/catalog/apis.json and its SRS row: NFR-COR-2 for every quote, NFR-COR-3 for the two decoders, FR-API-6 for the summary field.
2. On every API try the refusals: a key-like input, an unknown field, an amount with a fraction where the unit is lamports, an empty input. Each must answer a registered error code. A panic is a Fail.
3. Every vector names a source. For at least one third of them, check that the cited transaction, account or counter exists on mainnet, with read-only calls to the public endpoints in packages/catalog/rpc/solana.json.
4. Audit the lanes' reports: each claim "output field, file:line, vector" must hold in the code. An unsupported claim is a Fail. A missing MEM note or context.md line is a finding.
5. Write governance/product/design/solana-rollout/V1-verdict-<date>.md: one table per API with Pass, Fail or Question per check, each with the command, its exit code and the vector. A Question states what only the founder can decide, what ships meanwhile and what changes otherwise. Open the file in a pull request into feat/solana-apis.
No open Fail goes into main.
```

```text
You are the hostile reviewer of the Solana rollout. Review the whole diff main...feat/solana-apis. You did not build any lane. Your worktree is ../snapfzz-wt/v2 on branch wt/solana-v2. Mandate: every piece of technical debt is eliminated or mitigated. Nothing is carried silently.
1. Debt scan: unfinished-code markers; code duplicated between lanes, or copied out of decode/ or the shared modules instead of imported; two validators for the same thing that drifted; unwrapped errors; money as a float; an IDL written by hand; dead code; a private key, seed or signature that is accepted, logged or echoed.
2. Rules: ADR-006 (no private keys, unsigned output), ADR-010 (catalog first), ADR-027 (every API through a builder), ADR-042 (RPC only through ctx.rpc, every method listed), ADR-051 (contracts in packages/contracts), NFR-COR-2 and NFR-COR-3 (is each quote and each decoder really compared with an independent source?).
3. Ownership: list every file the diff touches and check it against section 5 of the plan. A lane that wrote outside its files is a Send-back.
4. Test quality: for each lane the red run is in its report; no test was weakened to pass; every error a builder declares has a vector.
5. Run `bun run gate` yourself, through heavy-gate, and record the exit code.
6. Write governance/product/design/solana-rollout/V2-debt-register-<date>.md: each item Eliminated (how), Mitigated (mechanism and residual risk), Accepted (reason and where it is tracked) or Sent back (owning lane and the fix required), every entry with file:line and evidence. Open the file in a pull request into feat/solana-apis.
Zero unhandled items, or the epic goes back.
```

```text
You are the remediation agent of the Solana rollout, after both judges. You did not build any lane. Inputs: V1-verdict-<date>.md and V2-debt-register-<date>.md in governance/product/design/solana-rollout/. Your worktree is ../snapfzz-wt/remediation on branch wt/solana-remediation.
1. Re-derive the fix list from both files. For every V1 Fail and every V2 Sent-back item: fix it, one commit per item, the message citing the item, with the same Definition of Done as a lane (section 6).
2. Product questions (which venues, which programs in v1, a field name) are not yours to decide. Write each as a question for the founder: what ships meanwhile, what changes otherwise.
3. Write governance/product/design/solana-rollout/remediation-<date>.md: every judge item, fixed (commit), deferred (reason and where it is tracked) or put to the founder (drafted question). Nothing vanishes. Collect every open question of the whole epic into open-questions-<date>.md in the same folder (section 11).
4. Open one pull request into feat/solana-apis with the commits and the two files.
```

## 11. Outside the epic, open questions, dispatch checklist

**Found on `main` on 2026-12-08, outside this epic:**

1. **Engine-host pool race** (MEM-060). A call that expires in the pool queue can answer 500 `internal` instead of 503 `upstream_unavailable`. It fails one gate test in about 2 of 30 runs. Fix proposed, not applied.
2. **`rpc_url` override (FR-API-5).** The SRS requires an optional `rpc_url` override, on PRO and MAX, for every API that reads chain state (`SRS.md:129`). `rpc_url` is in no package on `main`. This plan follows the code: the 4 RPC APIs take no override. Decision for the founder: build it for every chain in its own change, or change the SRS.
3. **Vector path (FR-API-4).** The SRS says vectors live under `packages/<chain>/core/tests/vectors/` (`SRS.md:128`). The repo and the `add-api` skill use `packages/<chain>/vectors/`. This plan follows the repo.

**Open questions.** Every question a lane, a judge or the remediation agent raises goes into `governance/product/design/solana-rollout/open-questions-<date>.md`, linked from the epic PR, in four groups: decisions for the founder (what ships meanwhile and what changes otherwise), engineering items, findings that were already on `main`, and resolved items with their commit. A decision for the founder is also recorded as a DEC with `Status: Open` (`.claude/skills/write-adr`) and listed in `governance/context.md`. Nothing raised anywhere is dropped.

**Dispatch checklist:**

1. The founder confirms section 9. Nothing is dispatched before.
2. The orchestrator checks that no open branch touches `packages/solana`, `packages/contracts` or `packages/jobs`, and sets up the lane agent definition on the model of G17.
3. Create and push `feat/solana-apis` from `main`. Dispatch Wave 0 in its worktree. Review. Merge on GitHub into the epic branch.
4. Dispatch `math`, `keys`, `idl` and `pure-tx`, each in its own worktree. Collect the conviction blocks and answer each before its lane writes code.
5. Merge those four in the order of section 3, each after its rebase and a passing gate. The others rebase.
6. Dispatch `decode` and merge. Dispatch `chain-tx` and merge. Dispatch `job` and merge.
7. The timing step after the lanes (section 4).
8. V1. The founder sees the verdicts.
9. V2.
10. Remediation. Fixed items are verified again.
11. One PR from `feat/solana-apis` into `main`, with the three reports and the open-questions file. The founder approves and merges.
12. Deploy, publish and the VPS are separate instructions from the founder.
