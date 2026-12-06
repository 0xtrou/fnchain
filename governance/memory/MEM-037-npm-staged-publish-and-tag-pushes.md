# MEM-037 · npm shows a 0.0.0-stage version first; this environment cannot push git tags

- Date: 2026-12-06. Source: publishing `@snapfzz/cli@0.1.0`. Related: DEC-057, ADR-039, ADR-037.
- **npm staged publish.** Right after `npm publish`, the registry listed only `0.0.0-stage` as `latest`; the real `0.1.0` appeared about two to three minutes later and became `latest`. The `0.0.0-stage` entry stayed in the version list. Wait for the real version before telling anyone to install, and check with `curl https://registry.npmjs.org/@snapfzz%2fcli`.
- **Tags.** In the Claude Code cloud environment, `git push origin <tag>` is refused with HTTP 403 by the git proxy, while branch pushes work. Release tags (`v*`) are created locally; the founder pushes them, or a session with tag rights does.
- **Install check.** `npm i @snapfzz/cli` then `snapfzz status` against production confirms the package works without signing in.
