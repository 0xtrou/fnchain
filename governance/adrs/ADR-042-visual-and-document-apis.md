# ADR-042 · Visual and document APIs: images and PDFs built in the Worker

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-001](ADR-001-functional-apis-only.md), [ADR-004](ADR-004-three-plans-benefits-gacha.md), [ADR-027](ADR-027-api-engine-factory-builder.md)
- Supersedes in part: [ADR-002](ADR-002-cloudflare-primary-platform.md), the line "HTML → PDF/PNG uses Browser Run" (the founder chose PDFs built in Rust, 2026-12-06)

## Context
The `viz` group (PnL card, chart, money-flow diagram, launch card) and three document APIs (invoice, receipt, statement) were in the catalog without code. They return images and PDFs, so they need a renderer, fonts, a way to return big outputs and a way to test them. The perks `pnl_unlimited`, `pnl_7d` and `pdf_200` already existed in billing, and `white_label_cards` had no effect.

## Decision
1. **Images are SVG text, then PNG.** A shared crate `packages/shared/render` builds the SVG (stable text: two decimals, escaped text, no clock, no randomness) and rasterizes it with `resvg` and the embedded Geist fonts (Latin subset, OFL). Layout uses basic float arithmetic only, so the same input gives the same bytes on every platform (checked: PNG bytes from the wasm Worker equal the native ones).
2. **Output is one inline object.** `{ format, content_type, width, height, encoding, bytes, sha256, alt, data }`: PNG as base64, SVG as text. Images stay under about 200 KB, so no R2 link. `scale` is 1 or 2; the longest side is at most 4,096 pixels.
3. **Domains.** The chain-agnostic `multi.*` APIs live in the new `util` domain (`packages/util`, Worker `snapfzz-util-render`, binding `UTIL`); `solana.card.launch` lives in `solana` (`packages/solana`, Worker `snapfzz-solana-chain`, binding `CHAIN_SOLANA`). Both use the shared render crate; neither depends on the other.
4. **Inputs are caller data.** The chart takes Binance kline rows, CoinGecko OHLC rows or objects; nothing reads a market. The flow diagram draws the names the caller sends and never labels an address (ADR-001). Amounts stay decimal strings; returns and totals use exact integer arithmetic.
5. **Documents are SVG pages, then PDF, in Rust.** `packages/util/core/src/docs` lays out A4 pages as SVG in PDF points (a cursor, word wrap measured with the embedded fonts, tables that repeat their header, QR codes as vector paths, a footer with page numbers) and `shared/render` turns the pages into one PDF with `svg2pdf`: Geist embedded as a subset, text stays selectable. No browser, no token, no Browser Run (MEM-040 records why it was dropped). The PDF holds no clock, so the same input gives the same bytes, on native and on wasm, and a vector pins the PDF's SHA-256. `svg2pdf` is vendored in `shared/render/vendor/svg2pdf` with two changes that make the bytes repeat (ordered maps; a hash that does not depend on pointer width), described in its README.
6. **White label is a flag from billing.** The AccountDO reply to `reserve` carries `white_label`; the gateway sends `X-Snapfzz-White-Label: 1` to the domain Worker; `Ctx.white_label` reaches the handler. Cards, charts, diagrams and documents then drop the Snapfzz mark and site, and may show the caller's `brand_name` text. `white_label_cards` is pickable (PRO and MAX).
7. **Vectors.** `output_digest` in a vector maps a JSON pointer to the SHA-256 of the string returned there, so a PNG is pinned by digest and an SVG by its text. `ctx: { white_label: true }` sets the perk in a vector. Maintainers regenerate outputs with `cargo run --release -p snapfzz-util-core --example util_vectors` (and the same for `solana`) and review the diff.

## Consequences
- Worker size (MEM-039): about 5.6 MB wasm (1.9 MB gzip) for `util` and 3.0 MB (1.1 MB gzip) for `solana`, far under the 64 MiB limit; first request about 40 ms. A 1x PNG takes about 110 to 270 ms of CPU, 2x about twice that; SVG takes under 10 ms.
- Changing a layout changes the digests; that is a deliberate vector refresh, and each refresh is reviewed as images.
- Documents run in the `worker` runtime: the catalog `runtime` of the three document APIs is `worker` and the `BR` dependency is gone. A PDF takes 10 to 100 ms; the three-QR invoice is the slowest.
- Fonts cover Basic Latin, Latin-1, Latin Extended and Vietnamese; the dong sign and other scripts are not in the subset.
- `multi.statement.render` is a job in the catalog. Its pages are laid out and tested (500 entries make 8 or more pages) but the API is not in the engine until the jobs domain runs it.
- The vendored crate must be kept: if it is replaced by upstream, PDF bytes stop repeating between runs and the vectors fail.
