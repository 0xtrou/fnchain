# Util domain

Chain-agnostic (`multi.*`) APIs, built on the API engine (ADR-027). Served by Worker `fnchain-util-render` (gateway binding `UTIL`).

Live:
- `multi.chart.render`: Binance-style candlestick chart from Binance klines, CoinGecko OHLC or objects. MA, EMA, Bollinger bands, volume, dark or light.
- `multi.card.pnl`: PnL share card with the return, realized PnL, price path and metrics.
- `multi.flow.render`: money-flow diagram, one column per hop, bands sized by USD value or amount, bridges marked.
- `multi.invoice.render`, `multi.receipt.render`: A4 PDFs built in the Worker (SVG pages, `svg2pdf`). The invoice adds payment URIs and QR codes; the receipt adds a balanced journal entry. Same input, same bytes.

Laid out but not in the engine: `multi.statement.render` (`core/src/docs/statement.rs`), a job in the catalog.

- `core/`: pure Rust. `chart/`, `pnl/`, `flow/`, `docs/` (`layout.rs` is the page layout). `errors.rs` is the `util.*` registry.
- `workers/render/`: the Worker. Needs only `INTERNAL_SECRET`.
- `vectors/`: golden vectors. PNGs and PDFs are pinned by SHA-256 (`output_digest`), SVG by text. Regenerate after a deliberate layout change: `cargo run --release -p fnchain-util-core --example util_vectors -- <preview dir>`, then look at the images in the preview dir.

Perks: `pnl_unlimited` and `pnl_7d` make `multi.card.pnl` and `multi.chart.render` free; `white_label_cards` removes the Fnchain mark (`Ctx.white_label`); `pdf_200` covers the `document` tier.
