# MEM-026 · Pages rendered on the Worker: no node_modules, and no opacity-0 entrances

- Date: 2026-12-05 (production incident on snapfzz.com; Lighthouse 12 mobile runs).
- The home page is rendered on the `snapfzz-web-web` Worker (OpenNext), not prerendered. Its metadata imports every `opengraph-image.tsx`, so a top-level `readFile` of `node_modules/geist/...ttf` in `lib/og.tsx` threw on import, and the page showed "This page couldn't load" (React error 441, an error inside the RSC stream). Prerendered OG routes were also rendered on the Worker and returned 500.
  - Guard: never read files at module top level in code a page imports. `lib/og.tsx` reads fonts on first render, from disk at build time and through the `ASSETS` binding on the Worker (`scripts/sync-brand.ts` copies them into `public/brand/og/`).
  - Check after every web deploy: open `https://snapfzz.com/` in a headless browser and look for `pageerror`; fetch an `og:image` URL.
- Home mobile Performance was 78–87. The LCP element (the hero h1) started at opacity 0 because `motion.css` faded in `main > *`; its paint waited for the animation, so Lighthouse put all scripts on the LCP path (render delay ~3 s). A transform-only entrance on public pages gave 91–98.
  - Guard: no entrance animation from opacity 0 on public pages above the fold.
- A deploy from the shared checkout picks up other agents' uncommitted files. Deploy from a clean `git worktree` at a known commit.
- Related: DEC-045, DEC-047, ADR-021.
