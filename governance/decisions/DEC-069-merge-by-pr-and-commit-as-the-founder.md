# DEC-069 · Every merge into main is a pull request the founder approves; commits carry the founder's identity

- Status: Decided
- Date: 2026-12-06
- Decided by: founder (2026-12-06)
- Supersedes: DEC-056 (agents no longer merge into main themselves)
- Depends on: ADR-021

## Decision
- Agents never merge into `main` and never push to it. Every change goes on a branch, passes `bun run gate` on that branch, and is opened as a pull request. The founder approves and merges it.
- "Deploy" from the founder means: deploy what is on `main`. A change that is not merged yet is not deployed; the agent opens the PR and waits.
- Commits are authored and committed as the founder's GitHub identity (`trou`, the GitHub noreply address), set in the repository's git config. The agent's `Co-Authored-By:` trailer stays at the end of every commit.
- History before this decision was rewritten to the same identity and published as the new `main` (2026-12-06); release tags were moved to the rewritten commits.

## Consequences
- The husky `pre-merge-commit` gate still runs when the founder merges locally; for merges on GitHub, the agent's gate run on the branch is the check, and CI repeats it.
- Agents report the PR link and stop; follow-up work goes into the same PR or a new one.
