# DEC-058 · The Odoo console is outside the app version

- Status: Decided
- Date: 2026-12-06
- Decided by: founder ("odoo là internal, không count odoo vào nhé"; "vậy thì lấy version cao nhất trên npm packages đi")
- Supersedes: none (narrows DEC-057)
- Depends on: DEC-057, ADR-039, ADR-023

## Decision
- The internal Odoo console (`packages/admin` and its addons) is not part of the one app version. Its addons keep Odoo's `19.0.x.y.z` versions, and `scripts/version.ts` skips `packages/admin`.
- The app version is the highest version of the Snapfzz packages on npm: `@snapfzz/cli` 0.1.0 on 2026-12-06 (the `0.0.0-stage` entry is npm's staging placeholder, MEM-037). The Workers, the web app and every other package carry 0.1.0.
