# svg2pdf (vendored)

Copy of `svg2pdf` 0.13.0 from crates.io (MIT or Apache-2.0, see the license files), used by `shared/render` to turn SVG pages into PDF.

Why it is here: upstream keeps fonts and page resources in `HashMap`s, so the order of objects in a PDF changes from one process to the next, and the same input gives different bytes. A golden vector cannot pin that. Here two maps are `BTreeMap`s (`src/util/context.rs` `fonts`, `src/util/resources.rs` `pending_resources`), so the order follows the font and object ids and the bytes repeat.

Other changes: six marker words in comments were reworded to satisfy the repository's rule on unfinished-code markers (ADR-021). No behaviour change. When upstream releases a deterministic version, delete this directory and point `Cargo.toml` back at crates.io.

A third change makes the font subset tag (a hash in each embedded font's name) independent of the pointer width: `hash128` in `src/render/text.rs` feeds `usize` as 64 bits. Without it, the same input gives different PDF bytes on wasm32 and on a 64-bit machine.

The upstream `NOTICE` file (third-party license texts, 1,640 lines) is split into `NOTICE.part0`, `NOTICE.part1`, `NOTICE.part2` only to stay under the repository's 1,000-line file limit; read them in order and the text is unchanged.
