# ADR-042 · Visual and document APIs: SVG rendered in the Worker, HTML rendered in Browser Run

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-001](ADR-001-functional-apis-only.md), [ADR-002](ADR-002-cloudflare-primary-platform.md), [ADR-004](ADR-004-three-plans-benefits-gacha.md), [ADR-027](ADR-027-api-engine-factory-builder.md)

## Context
The `viz` group (PnL card, chart, money-flow diagram, launch card) and three document APIs (invoice, receipt, statement) were in the catalog without code. They return images and PDFs, so they need a renderer, fonts, a way to return big outputs and a way to test them. The perks `pnl_unlimited`, `pnl_7d` and `pdf_200` already existed in billing, and `white_label_cards` had no effect.

## Decision
1. **Images are SVG text, then PNG.** A shared crate `packages/shared/render` builds the SVG (stable text: two decimals, escaped text, no clock, no randomness) and rasterizes it with `resvg` and the embedded Geist fonts (Latin subset, OFL). Layout uses basic float arithmetic only, so the same input gives the same bytes on every platform (checked: PNG bytes from the wasm Worker equal the native ones).
2. **Output is one inline object.** `{ format, content_type, width, height, encoding, bytes, sha256, alt, data }`: PNG as base64, SVG as text. Images stay under about 200 KB, so no R2 link. `scale` is 1 or 2; the longest side is at most 4,096 pixels.
3. **Domains.** The chain-agnostic `multi.*` APIs live in the new `util` domain (`packages/util`, Worker `snapfzz-util-render`, binding `UTIL`); `solana.card.launch` lives in `solana` (`packages/solana`, Worker `snapfzz-solana-chain`, binding `CHAIN_SOLANA`). Both use the shared render crate; neither depends on the other.
4. **Inputs are caller data.** The chart takes Binance kline rows, CoinGecko OHLC rows or objects; nothing reads a market. The flow diagram draws the names the caller sends and never labels an address (ADR-001). Amounts stay decimal strings; returns and totals use exact integer arithmetic.
5. **Documents are HTML first.** `packages/util/core/src/docs` composes an A4 HTML page as a pure function of the input (fonts inline, no network). The engine gets a `Pdf` port like `Rpc`: the Worker fills it with Browser Run (`/browser-run/pdf`, MEM-040); golden vectors fill it with a stand-in and pin the SHA-256 of the HTML. A browser stamps every PDF with a time, so a PDF hash is not a golden value.
6. **White label is a flag from billing.** The AccountDO reply to `reserve` carries `white_label`; the gateway sends `X-Snapfzz-White-Label: 1` to the domain Worker; `Ctx.white_label` reaches the handler. Cards, charts, diagrams and documents then drop the Snapfzz mark and site, and may show the caller's `brand_name` text. `white_label_cards` is pickable (PRO and MAX).
7. **Vectors.** `output_digest` in a vector maps a JSON pointer to the SHA-256 of the string returned there, so a PNG is pinned by digest and an SVG by its text. `ctx: { white_label: true }` sets the perk in a vector. Maintainers regenerate outputs with `cargo run --release -p snapfzz-util-core --example vectors` (and the same for `solana`) and review the diff.

## Consequences
- Worker size (MEM-039): about 3.7 MB wasm (1.3 MB gzip) for `util` and 3.0 MB (1.1 MB gzip) for `solana`, far under the 64 MiB limit; first request 37 ms. A 1x PNG takes about 110 to 270 ms of CPU, 2x about twice that; SVG takes under 10 ms.
- Changing a layout changes the digests; that is a deliberate vector refresh, and each refresh is reviewed as images.
- The PDF APIs are `beta` until a token with `Browser Run - Edit` is set on `snapfzz-util-render` and a real PDF is checked.
- `multi.statement.render` is a job in the catalog. Its page is composed and tested but the API is not in the engine until the jobs domain runs it.
