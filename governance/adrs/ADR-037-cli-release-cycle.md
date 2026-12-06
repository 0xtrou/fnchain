# ADR-037 · CLI release cycle: commands lock, conventional commits scoped `cli`, streamed output

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-036](ADR-036-snapfzz-cli-console-scope-approvals.md) (the CLI), [ADR-020](ADR-020-error-codes-and-docs-from-code.md) (docs from code), [ADR-021](ADR-021-local-release-gate.md) (release gate), [ADR-025](ADR-025-api-versions-as-products.md) (versions lock for APIs)
- Supersedes in part: ADR-036 decision 1 (the subpath list)

## Context
The founder asked that the CLI follow the factory builder and the release cycle, with a conventional-commit guard ("đưa vào factory builder luôn để cli follow release cycle, và conventional guard luôn em nhé"). Before release they asked for everything that was still missing: tests, security, performance, streaming results ("làm toàn bộ các phần thiếu trước khi release nhé. bao gồm test kỹ. security, performance, streaming results").

## Decision
1. **Exports.** `@snapfzz/cli` exports `.` (`run`, `registry`, `Api`), `/auth`, `/builder`, `/approvals` and `/tui`. Console and MCP commands live in the registry, not as separate subpaths.
2. **Commands lock.** `packages/cli/commands.lock.json` records each command's arguments, flags, approval rule and version as last released. `scripts/lock.ts --check` (release gate and CI) fails when a command changes without the bump it needs:
   - major: a command, argument or flag removed; a type changed; allowed values narrowed; something optional made required; the approval rule changed;
   - minor: an optional argument or flag added; values widened.
3. **Version from commits.** Commits that touch `packages/cli/` are scoped `cli` and touch nothing else (`scripts/scope.ts`, release gate and CI). `scripts/release.ts` reads the commits scoped `cli` since the last `cli-v*` tag:
   - breaking (`!` or `BREAKING CHANGE`): major; `feat`: minor; `fix` and `perf`: patch;
   - each one step lower while the version is 0.x;
   - raised to what the commands lock needs.

   It writes the version, the lock, `CHANGELOG.md` and the reference, then commits `chore(cli): release x.y.z` and tags `cli-vx.y.z`. It runs on a clean `main` only.
4. **Publishing is separate.** `release.ts --publish` typechecks, tests, builds and runs `npm publish`, and only for a tagged HEAD. It runs only when the founder asks. The npm token goes through a temporary npmrc, never on a command line.
5. **Reference from code.** `packages/cli/docs/reference.md` is generated from the registry. `bun run docs:build` and `docs:check` also run it.
6. **Streaming.** Long results print as they arrive, as NDJSON with `--json`:
   - `logs list --all` pages through the whole log;
   - `logs tail` follows new requests (polling `from`, deduplicated, backing off on 429);
   - `call --batch` runs one input per line, at most `--concurrency` calls in flight (1–16), waits out 429 and 503, and stops sending only when no later line can succeed (401, 403, 402);
   - `call --raw` streams the response body.
7. **Security.**
   - Server text is scrubbed of control characters and bidi overrides before it is printed.
   - The OAuth loopback ignores answers with a foreign `state` and escapes its page.
   - Approval links are built from the configured website origin, never taken from the answer.
   - Redirects are never followed.
   - The refresh lock lives in a private, owner-checked folder.
   - A warning is printed when an origin points outside snapfzz.com.
   - A second login revokes the first.
   - `logout` says when the server could not revoke.
8. **Performance.**
   - One bundled file, about 80 KB, starting in about 50 ms under Node 20.
   - One credential-store read per command.
   - `openapi.json` and the search index are cached on disk, fresh for 10 minutes, then revalidated with `If-None-Match`; a stale copy is used offline.
9. **Tests.**
   - Unit and in-process command tests run against a fake server and store.
   - An e2e suite runs the real commands on the local stack.
   - CI runs on Linux, macOS and Windows, with a round trip through each system's real credential store.

## Consequences
- A change that could break someone's script cannot reach main without a version that says so.
- The changelog is written from commit subjects, so `cli` commit subjects are written for users.
- Commits that touch the CLI and another package must be split.
- Publishing stays a deliberate step by the founder.
