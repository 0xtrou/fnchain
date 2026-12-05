# ADR-021 · Local release gate with husky; short files; no unfinished-code markers

- Status: Accepted
- Date: 2026-12-05

## Context
On 2026-12-05 the founder asked for the following ([DEC-022](../decisions/DEC-022-local-release-gate.md)):
- Releases must not depend on CI: a husky hook authorizes a merge into main.
- Only the merge into main runs the gate. No pre-push hook.
- A hook blocks files of 1,000 lines or more.
- A hook blocks TODO-style markers and comments that promise later work.

## Decision
1. **Husky 9.** `bun install` runs `prepare` → `husky`, which points `core.hooksPath` at `.husky/`. Hooks are plain shell files that call TypeScript scripts in `scripts/` (run with bun).
2. **`pre-commit`** checks the staged content:
   - `scripts/check-lines.ts --staged` refuses any text file of 1,000 lines or more. Exempt, each with a reason in the script: lockfiles, `packages/docs/generated/`, and the catalog data `packages/catalog/apis.json`.
   - `scripts/check-comments.ts --staged` refuses the following in code files (`.rs`, `.ts`, `.tsx`, `.css`, `.toml`, `.sh`, `.sql`, `.yml` and husky hooks):
     - TODO, FIXME, XXX, HACK and TBD;
     - "implement later", "fix later" and "for now";
     - the `todo!()` and `unimplemented!()` macros.
3. **`pre-merge-commit`** runs `scripts/release-gate.ts` only when the current branch is `main`. The gate runs:
   - the two checks above, over every tracked file;
   - commitlint on the merged commits;
   - `catalog:check` and `config:check`;
   - `cargo fmt --check`, `cargo clippy -D warnings` and `cargo test`;
   - `docs:check`;
   - web typecheck and tests, once `packages/web` exists.

   Any failure aborts the merge.
4. **How to release:**
   1. `git checkout main && git pull`.
   2. `git merge --no-ff <branch>`. The `--no-ff` matters: a fast-forward creates no merge commit, so the hook would not run.
   3. Push main.

   `bun run gate` runs the same gate by hand.
5. CI keeps running the same checks on pull requests as a second opinion. It is not required for a release.

## Consequences
- Merging through the GitHub web UI or the API skips local hooks. Releases go through a local `--no-ff` merge. Agents merge only when the founder asks (CLAUDE.md).
- `git commit --no-verify` skips the hooks. The release gate re-checks every file, so a skipped pre-commit is caught before main.
- Long files must be split into modules, which fits ADR-019.
