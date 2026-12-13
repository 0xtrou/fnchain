# shared/render

Image rendering for the visual APIs (ADR-043). No business logic.

- `svg.rs`: an SVG writer with stable output (two decimals, escaped text, one shape per line).
- `raster.rs`: SVG to PNG with `resvg` and four embedded Geist fonts (`fonts/`, Latin subset, OFL); `text_width` measures text with the same fonts.
- `pdf.rs`: SVG pages to one PDF with `svg2pdf` (vendored in `vendor/svg2pdf`, see its README for the two changes that make the bytes repeat).
- `image.rs`: `ImageOut`, the one inline image object every visual API returns, and `finish` (PNG base64 or SVG text).
- `brand.rs`: ink, teal #2BC4A8, the Fnchain mark (two interlocked links), card backdrop, footer, chain badges.
- `fmt.rs`: number text from decimal strings without floats. `time.rs`: UTC calendar text from Unix milliseconds.

Rules: no clock, no randomness, no network, no system fonts. Layout uses `+ - * /` and `sqrt` only, so SVG text and PNG bytes are identical on native and wasm.
