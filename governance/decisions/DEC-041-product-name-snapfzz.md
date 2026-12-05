# DEC-041 · The product is called Snapfzz

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("đổi tên app Snapfzz API thành Snapfzz thôi em nhé")
- Supersedes: the product name "Snapfzz API" from DEC-034 (the rest of DEC-034 stands)
- Depends on: DEC-034

## Decision
The product name is **Snapfzz**, everywhere a person or an agent reads it:
- the site and dashboard (logo text, page titles, footer);
- the sign-in email;
- the MCP server title and instructions;
- the generated OpenAPI title and `llms.txt`;
- living docs (CLAUDE.md, README, context, SRS).

"API" stays where it names a thing rather than the product: "API key", "Snapfzz APIs", the `/v1` API itself. The image lockup `snapfzz-api-lockup-*.svg` in the design system keeps its file name until the brand files are redrawn.

## Consequences
- Records written before this date keep the old name; they are not rewritten.
- Repository, package and Worker names (`gumpbox-api-platform`, `@snapfzz-api/*`, `snapfzz-*`) do not change.
