# DEC-059 · No hosted GPU for salt and vanity tools; they run locally and are free

- Status: Decided
- Decided: 2026-12-06 by Founder ("nếu chạy local rồi thì miễn phí và local hết, mình không host GPU luôn em nhé"; earlier: "oke, vậy cho miễn phí, nhưng cứ liệt kê miễn phí nhé, sau làm marketing cho brand cũng được")
- **Decision:**
  - Snapfzz does not host or rent GPUs for `evm.create2.salt`, `evm.create3.salt` and `multi.vanity.address`. There is no external GPU provider for them.
  - These tools run on the customer's own machine through the CLI. They are free and are still listed in the catalog, so they can be used in marketing for the brand.
  - They are not sold as a paid API.
- **Not decided here:** ZK proving (`multi.zk.prove`) also uses `external-gpu` and was part of DEC-003. It stays open as DEC-061.
- Decided by: Founder
- Depends on: ADR-040, ADR-006, ADR-007
- Supersedes: DEC-003
