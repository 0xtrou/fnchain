# DEC-061 · ZK proving (`multi.zk.prove`) and GPU

- Status: Open
- Raised: 2026-12-06 (split from DEC-003 when DEC-059 superseded it).
- **Question:** `multi.zk.prove` takes a circuit (Circom, Noir or SP1) and an input and returns a proof. It is `external-gpu`, quoted. Does it also run locally and free, is it dropped, or does it use a hosted GPU after all?
- **Notes:**
  - DEC-059 covers only the salt and vanity tools.
  - Proving cost depends on circuit size and proof system, and nobody has measured it for this catalog.
  - Hosted GPU would bring back the provider question (a pay-per-second API, billing that works without a US company).
- **Needed by:** Before Phase 4.
- Decided by: — (Founder)
- Depends on: DEC-059, ADR-007
- To decide: write a new DEC record that supersedes this one.
