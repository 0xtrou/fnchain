# DEC-022 · Husky gate on merge into main; no long files; no unfinished-code markers

- Status: Decided
- Decided: 2026-12-05 by Founder:
  - "Không phụ thuộc CI, cần husky hook để authorize valid release (merge vào main)";
  - "Không cần prepush, premerge vào main only";
  - "Viết luôn husky hook chặn file có 1000 dòng trở lên";
  - "Chặn luôn các todo, fix me, implement later…".
- **Decision:**
  - A husky `pre-merge-commit` hook runs the full release gate when merging into main. There is no pre-push hook.
  - A `pre-commit` hook blocks files of 1,000 lines or more, and unfinished-code markers.
  - Details: [ADR-021](../adrs/ADR-021-local-release-gate.md).
- Decided by: Founder
- Depends on: DEC-021
- Supersedes: —
