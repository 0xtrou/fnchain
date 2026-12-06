# ADR-040 · Salt and vanity tools run on the customer's machine

- Status: Accepted
- Date: 2026-12-06
- Supersedes in part: [ADR-007](ADR-007-async-jobs-and-gpu.md) (the `external-gpu` runtime and quoted GPU jobs, for the tools below)
- Builds on: [DEC-059](../decisions/DEC-059-no-hosted-gpu-salt-tools-run-local.md), [ADR-006](ADR-006-non-custodial-no-private-keys.md), [ADR-036](ADR-036-snapfzz-cli-console-scope-approvals.md)

## Context
- `evm.create2.salt`, `evm.create3.salt` and `multi.vanity.address` were `external-gpu`, quoted, with the provider open (DEC-003).
- Research on 2026-12-06 ([MEM-038](../memory/MEM-038-gpu-provider-research-salt-mining.md)):
  - a salt search is keccak brute force with no state, so interruptions cost no progress; each extra leading zero byte multiplies the work by 256;
  - free miners already exist (`create2crunch`, MIT; ERADICATE2; eth-vanity), and no paid CREATE2 salt service turned up in the search;
  - a hosted service would add a GPU provider, a watchdog for forgotten machines, quotes, refunds and spend risk for a product people can run themselves.
- The founder decided that these tools run locally and are free (DEC-059).

## Decision
1. **No hosted GPU for these tools.** Snapfzz does not rent or run GPUs for them, and no GPU provider is integrated.
2. **They run in the CLI** on the customer's GPU or CPU, and stay in the catalog as free tools so the brand can use them in marketing.
3. **Not sold as a paid API.** No quote, no credits, no `external-gpu` job for them.
4. **Runner rules** for when the code is written:
   - the miner is based on `create2crunch` (MIT, OpenCL), with its licence notice kept; the Profanity family is not used (licence unconfirmed, and its key generation was broken in 2022);
   - the CREATE3 kernel has to be written, because no miner found covers it;
   - the program is downloaded by the CLI with a pinned checksum and a signature (ADR-036, ADR-037 apply);
   - the CLI checks that the salt gives the intended address before it reports success;
   - `multi.vanity.address` never sends the customer's key material anywhere. The partial key stays on the machine (ADR-006).
5. **`evm.uniswap-v4.hook-salt` is unchanged.** Flag-only searches stay on the Worker; searches that also want leading zeros use the local runner.

## Consequences
- No GPU spend, no provider account and no spend cap to manage for these tools.
- FR-JOB-6 (quotes) is not needed for them; Phase 4 shrinks to ZK proving, which is open (DEC-061).
- Follow-ups, each through its own skill and not part of this record:
  - `catalog-update`: a way to mark a tool as free and local, and the right `runtime` and tier for the three entries (`evm.create3.salt` currently has `credit_tier: container` with `credits_per_call: "0.5"` while its runtime is `external-gpu`);
  - `pricing-config`: the `vanity_easy` benefit and the `vanity_medium` gacha reward give hosted jobs that no longer exist (DEC-060);
  - the CLI: the local runner, in `packages/cli`, scoped `cli`.
- Customers without a GPU can run the miner on a CPU, which is slow for more than five leading zero bytes. That is accepted.
