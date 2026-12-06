# DEC-019 · Packages split by business domain

- Status: Decided
- Decided: 2026-12-05 by Founder ("packages nên chia theo domain/business em nhé, tránh gây rắc rối khi debug").
- **Decision:**
  - Each package is one domain or business area, and holds that domain's logic, Workers, containers, migrations and tests.
  - Details: ADR-019.
- Decided by: Founder
- Depends on: DEC-018, ADR-018
- Supersedes: the code-folder part of DEC-018
