# DEC-056 · "Deploy" means merge into main, then deploy

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("merge main và deploy đi, từ giờ deploy nghĩa là merge main và deploy nhé")
- Supersedes: none
- Depends on: ADR-021

## Decision
- When the founder says "deploy", the agent merges the work branch into `main` through the release gate (`git merge --no-ff`, husky `pre-merge-commit` runs `scripts/release-gate.ts`), pushes `main`, then deploys what changed with `bun scripts/deploy.ts`.
- If the gate fails, nothing is deployed; the agent fixes the cause or reports it.
- Pushes to `main` without a "deploy" (or an explicit merge request) stay forbidden.
