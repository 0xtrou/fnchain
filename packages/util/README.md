# Util domain

Chain-agnostic (`multi.*`) APIs, built on the API engine (ADR-027). Served by Worker `snapfzz-util-render` (gateway binding `UTIL`).

Live:
- `multi.chart.render`: Binance-style candlestick chart from Binance klines, CoinGecko OHLC or objects. MA, EMA, Bollinger bands, volume, dark or light.
- `multi.card.pnl`: PnL share card with the return, realized PnL, price path and metrics.
- `multi.flow.render`: money-flow diagram, one column per hop, bands sized by USD value or amount, bridges marked.
- `multi.invoice.render`, `multi.receipt.render` (beta): A4 HTML to PDF in Browser Run. The invoice adds payment URIs and QR codes; the receipt adds a balanced journal entry.

Composed but not in the engine: `multi.statement.render` (`core/src/docs/statement.rs`), a job in the catalog.

- `core/`: pure Rust. `chart/`, `pnl/`, `flow/`, `docs/`. `errors.rs` is the `util.*` registry.
- `workers/render/`: the Worker. Document APIs need secrets `BROWSER_RUN_TOKEN` and `CLOUDFLARE_ACCOUNT_ID` (MEM-040).
- `vectors/`: golden vectors. PNGs are pinned by SHA-256 (`output_digest`), SVG and HTML by text or hash. Regenerate after a deliberate layout change: `cargo run --release -p snapfzz-util-core --example vectors -- <preview dir>`, then look at the images in the preview dir.

Perks: `pnl_unlimited` and `pnl_7d` make `multi.card.pnl` and `multi.chart.render` free; `white_label_cards` removes the Snapfzz mark (`Ctx.white_label`); `pdf_200` covers the `document` tier.
