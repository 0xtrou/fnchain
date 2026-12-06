# ADR-044 · PDFs are built in Rust from SVG pages, not in a browser

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-043](ADR-043-visual-and-document-apis.md), [ADR-027](ADR-027-api-engine-factory-builder.md)
- Supersedes in part: [ADR-002](ADR-002-cloudflare-primary-platform.md), the line "HTML → PDF/PNG uses Browser Run"

## Context
The document APIs (invoice, receipt, statement) were catalogued as `browser-run`. A first version composed HTML and sent it to Cloudflare Browser Run. That needs an API token with a permission the environment's token does not have (MEM-044), is limited to 30 requests a second on Paid and 1 every 10 seconds on Free, costs Browser Run time, and returns PDFs stamped with the time they were made, so no golden vector can pin them. The founder chose PDFs built inside the Worker (2026-12-06).

## Decision
1. **SVG pages, then PDF.** `packages/util/core/src/docs` lays out A4 pages as SVG in PDF points (a cursor, word wrap measured with the embedded fonts, tables that repeat their header, QR codes as vector paths, a footer with page numbers) and `shared/render` turns the pages into one PDF with `svg2pdf`: Geist embedded as a subset, text stays selectable. No browser, no token, no Browser Run (MEM-044 records why it was dropped). The PDF holds no clock, so the same input gives the same bytes, on native and on wasm, and a vector pins the PDF's SHA-256. `svg2pdf` is vendored in `shared/render/vendor/svg2pdf` with two changes that make the bytes repeat (ordered maps; a hash that does not depend on pointer width), described in its README.
2. **Runtime.** The catalog `runtime` of `multi.invoice.render`, `multi.receipt.render` and `multi.statement.render` is `worker` and the `BR` dependency is gone. The engine has no PDF port and the Worker has no `BROWSER_RUN_TOKEN`.
3. **Vectors** pin the PDF by `output_digest` (SHA-256 of the base64) and the PDF's own `sha256` field.

## Consequences
- A PDF takes 10 to 100 ms; the three-QR invoice is the slowest.
- Fonts cover Basic Latin, Latin-1, Latin Extended and Vietnamese; the dong sign and other scripts are not in the subset.
- `multi.statement.render` is a job in the catalog. Its pages are laid out and tested (500 entries make 8 or more pages); it is a job (`Api::builder().job(validate, run)`, catalog runtime `queue-r2`), its result file is the PDF, and a job vector pins the file by `dataset_sha256`.
- The vendored crate must be kept: if it is replaced by upstream, PDF bytes stop repeating between runs and the vectors fail.

## Where it runs (open)
The jobs Worker must stay under the Workers Free limit of 3 MB gzip, and the util engine adds 1.2 MB gzip to it (MEM-043), so it does not carry the util engine. The orchestrator moves heavy work to the VPS engine host (ADR-045, `claude/vps-engine-host`). Until that host is in main, `multi.statement.render` has a catalog version and golden vectors but no executor: the jobs Worker does not know the API. Proposal: the VPS engine host lists `snapfzz_util_core::engine()` (statement included), and the jobs Worker forwards statement jobs to it with the signed internal contract.
