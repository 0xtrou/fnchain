# DEC-057 · One version for the whole app

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("versioning sai rồi, theo versioning của cả app nhé! tất cả phải release chung version!")
- Supersedes: none (the CLI-only version line of ADR-037 is replaced by ADR-039)
- Depends on: ADR-021, ADR-037, DEC-056

## Decision
- Snapfzz has one version. The Workers, the web app, the console addons' package and `@snapfzz/cli` are released together under it.
- Releases are tagged `v<version>`. There are no per-package tags such as `cli-v*`.
- The first release is 0.1.0, published on 2026-12-06 (the CLI on npm as `@snapfzz/cli@0.1.0`).
