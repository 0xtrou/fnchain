# ADR-039 · One app version, one release script, one changelog

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-021](ADR-021-local-release-gate.md) (release gate), [DEC-057](../decisions/DEC-057-one-version-for-the-whole-app.md) (one version)
- Supersedes in part: [ADR-037](ADR-037-cli-release-cycle.md) decisions 3 and 4 (the CLI's own version, `cli-v*` tags and `packages/cli/scripts/release.ts`)

## Context
ADR-037 gave the CLI its own version from commits scoped `cli` and its own `cli-v*` tags. The founder decided that the whole app is released under one version (DEC-057).

## Decision
1. **One source.** The version lives in `[workspace.package] version` in the root `Cargo.toml` (it is also what the Workers report). Every `package.json` (root and `packages/*`), `packages/cli/src/version.ts` and the `package` field of `packages/cli/commands.lock.json` carry the same number.
2. **Guard.** `bun scripts/version.ts --check` fails when any of them disagrees. It runs in the release gate ("one version across the app") and in `scripts/release.test.ts`.
3. **Release script at the root.** `bun scripts/release.ts` (`bun run release`):
   - plan (no flag): reads every conventional commit since the last `v*` tag (merges and `chore(release)` skipped): breaking major, `feat` minor, `fix` and `perf` patch, one step lower while the version is 0.x, raised to what the CLI commands lock needs (ADR-037 decision 2 stays);
   - `--apply` on a clean `main`: writes the version everywhere, the CLI lock and reference, `Cargo.lock` for the workspace, and an entry in the root `CHANGELOG.md` (each line names its scope); commits `chore(release): x.y.z` and tags `vx.y.z`;
   - `--publish`: typechecks, tests, builds and publishes `@snapfzz/cli` at the tagged version, with `NPMJS_API_KEY` through a temporary npmrc. Only when the founder asks.
4. **Deploy stays separate.** The platform deploys with `bun scripts/deploy.ts` as before (DEC-056).
5. **CLI scope rule.** Commits that touch `packages/cli/` are still scoped `cli` and touch nothing else, except the `chore(release)` commit, which writes the version in every package.

## Consequences
- One number answers "what is running": the site, the API's `X-Snapfzz-Version` and `snapfzz --version` agree.
- A CLI-only fix still raises the app version, and a platform feature raises the CLI's version.
- `packages/cli/CHANGELOG.md` keeps the 0.1.0 history and points to the root changelog.
