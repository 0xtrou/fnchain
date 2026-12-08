# MEM-063 · `bun run gate` by hand checked no commit message

- Date: 2026-12-08.
- Source: `scripts/release-gate.ts` before and after the change; the `commitlint` job of CI on PR #36 and PR #37; `scripts/commit-range.test.ts`.
- Related: ADR-021, DEC-069.

## What happened
- The gate's "commit messages" and "cli commits scoped cli" steps took the range `HEAD` to `MERGE_HEAD`, and `HEAD` to `HEAD` when no merge was in progress. Run by hand on a branch (`bun run gate`), both steps checked no commit and printed `ok`.
- On 2026-12-08 two commits whose subject began with an upper-case word (`docs(mem): MEM-061 …` and `docs(mem): MEM-062 …`) passed the local gate that way. CI's `commitlint` caught them (`subject-case`), and they were reworded before the merge.
- Shown on the fix branch, with a commit `Fix(repo): …` in place: the old range answered exit 0, the new range exit 1 with `subject-case`, `type-case` and `type-enum`.

## Rule
- A gate step has to fail on a commit that breaks its rule, also when the gate runs by hand. The range comes from `scripts/commit-range.ts`: `HEAD` to `MERGE_HEAD` from the hook, and the merge-base with `origin/main` to `HEAD` by hand. `scripts/commit-range.test.ts` builds a repository in a temporary folder and checks the three cases.
- `ok` on a step that checked nothing is not evidence. When a step's outcome depends on a range, look at what the range holds before trusting it.
