# DEC-062 · Every GPU tool goes to the CLI, free, and is listed as free

- Status: Decided
- Decided: 2026-12-06 by Founder ("tất cả đưa xuống cli, miễn phí, nhưng cần liệt kê miễn phí trên docs và các trang marketing nhé")
- **Decision:**
  - Every API that needed a GPU runs in the CLI on the customer's machine and is free: the salt and vanity tools (DEC-059) and ZK proving (`multi.zk.prove`).
  - Snapfzz hosts no GPU for any API.
  - Each of these tools is listed as free on the docs and on the marketing pages (home, catalog, pricing).
- Decided by: Founder
- Depends on: DEC-059, ADR-041
- Supersedes: DEC-061 (also widens DEC-059 from the salt and vanity tools to every GPU tool)
