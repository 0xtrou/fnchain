# DEC-063 · No cloud runtime and no cloud spend for the local tools

- Status: Decided
- Decided: 2026-12-06 by Founder ("mình không host em nhé (không trả tiền runway cloud nào cho các endpoint này vì đã local first, cli, miễn phí rồi)")
- **Decision:**
  - The four local tools (`evm.create2.salt`, `evm.create3.salt`, `multi.vanity.address`, `multi.zk.prove`) are not hosted at all: no GPU, no Worker, no container, no queue, no storage, and no cloud bill of any kind.
  - They run only in the CLI on the customer's machine, and the CLI downloads the runner from a static, signed release file.
  - This makes the "no hosted GPU" wording of DEC-059 and ADR-041 mean "nothing hosted".
- Decided by: Founder
- Depends on: DEC-059, DEC-062, ADR-040, ADR-041
- Supersedes: none (clarifies DEC-059 and DEC-062)
