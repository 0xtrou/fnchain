# MEM-039 · resvg in a Worker: size, speed and determinism

- Date: 2026-12-06. Source: `worker-build --release` and `wrangler dev` (workerd, local) on this repo's visual APIs. Related: ADR-042, MEM-001.
- **Size.** `snapfzz-util-render` is 3.65 MB wasm after `wasm-opt` (1.28 MB gzip); `snapfzz-solana-chain` is 2.99 MB (1.08 MB gzip). Raw `cargo build` output is 5.3 and 4.8 MB before `wasm-opt`. The limit is 64 MiB uncompressed (MEM-001). Fonts are 4 Latin-subset TTF files, about 90 KB in all.
- **Startup.** First `/health` in workerd: 37 ms, under the 1 s limit.
- **CPU per call** (workerd, one core): 1200 by 630 PNG about 260 ms, 1200 by 675 chart PNG about 115 ms, SVG 5 to 8 ms. Native release is faster: 40 to 180 ms for 1x PNG, 320 to 510 ms for 2x. This needs Workers Paid for CPU time; the free plan allows 10 ms.
- **Determinism.** The PNG bytes from workerd equal the native bytes for every vector tried, so a PNG digest in a golden vector holds on both. It was checked on x86-64 only; if a vector fails on another CPU, regenerate on that CPU and compare the images before changing the digest.
- **Fonts.** `resvg` takes TTF, not WOFF2; the repo's Geist files were WOFF2, so they were converted and subset with `fontTools` (`--layout-features=kern,liga,tnum,zero --no-hinting`). Text outside Basic Latin and Latin-1 renders as missing glyphs on images; documents fall back to system fonts in the browser.
- **Text width.** `snapfzz_shared_render::raster::text_width` measures with the embedded fonts, so pills and labels never overlap.
- **Library facts.** `resvg` 0.50 with `default-features = false, features = ["text"]` builds for wasm32 with no extra setup. `usvg::Tree::root().abs_bounding_box()` returns an `Option`. Clippy 1.100 rejects `add`, `sub`, `mul` and `cmp` as method names on a type that is not the operator trait.
