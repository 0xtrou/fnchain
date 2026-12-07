# DEC-071 · Agents test in their own container and do not wait for CI

- Status: Decided
- Date: 2026-12-07
- Decided by: founder (2026-12-07)
- Supersedes: none
- Depends on: ADR-021, DEC-069

## Decision
- Agents do not wait for GitHub Actions before they report a pull request, or before they merge one the founder has told them to merge.
- The check is the agent's own run in its container: `bun run gate` on the branch, plus any other test the change needs (Playwright, `cargo test`, dev server, Docker), run in the container.
- CI stays a second opinion. A CI failure found later is fixed in a new pull request.

## Consequences
- Agents spend no time polling CI. They report or merge as soon as the local run passes.
- When a check cannot run in the container (a tool or network limit), the agent says which check it skipped and why, instead of waiting for CI to cover it.
