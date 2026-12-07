// Copies the brand marks from packages/design-system into public/brand so Next can serve them.
// public/brand is gitignored: the design-system package stays the single source.
import { cpSync, mkdirSync, readdirSync } from "node:fs";
import path from "node:path";
import { MARKDOWN_FILES } from "../lib/agent-docs";

const src = path.join(import.meta.dir, "../../design-system/brand");
const dest = path.join(import.meta.dir, "../public/brand");
mkdirSync(dest, { recursive: true });
for (const file of ["snapfzz-api.svg", "snapfzz-api-32.png", "snapfzz-api-180.png", "snapfzz-api-192.png", "snapfzz-api-512.png"]) {
  cpSync(path.join(src, file), path.join(dest, file));
}
// Official sign-in and app marks (see providers/README.md for sources).
mkdirSync(path.join(dest, "providers"), { recursive: true });
for (const file of readdirSync(path.join(src, "providers")).filter((f) => f.endsWith(".svg"))) {
  cpSync(path.join(src, "providers", file), path.join(dest, "providers", file));
}

// Official chain marks shown on blog covers (see chains/README.md for sources).
mkdirSync(path.join(dest, "chains"), { recursive: true });
for (const file of readdirSync(path.join(src, "chains")).filter((f) => f.endsWith(".svg"))) {
  cpSync(path.join(src, "chains", file), path.join(dest, "chains", file));
}

// Fonts for the Open Graph images (lib/og.tsx). A Worker has no node_modules, so a page rendered
// there reads them from the static assets instead.
const fonts = path.join(import.meta.dir, "../node_modules/geist/dist/fonts");
mkdirSync(path.join(dest, "og"), { recursive: true });
for (const file of ["geist-sans/Geist-Regular.ttf", "geist-sans/Geist-Medium.ttf", "geist-sans/Geist-SemiBold.ttf", "geist-mono/GeistMono-Medium.ttf"]) {
  cpSync(path.join(fonts, file), path.join(dest, "og", path.basename(file)));
}

// Generated reference files served as-is (ADR-020): llms.txt and llms-full.txt for agents and LLM
// search (llmstxt.org), openapi.json for tools, and every reference page as Markdown under /docs, so the
// links in llms.txt and the relative links between the pages resolve. All of public/docs is gitignored.
const gen = path.join(import.meta.dir, "../../docs/generated");
const pub = path.join(import.meta.dir, "../public");
for (const file of ["llms.txt", "llms-full.txt", "openapi.json"]) {
  cpSync(path.join(gen, file), path.join(pub, file));
}
for (const { from, to } of MARKDOWN_FILES) {
  mkdirSync(path.dirname(path.join(pub, to)), { recursive: true });
  cpSync(path.join(gen, from), path.join(pub, to));
}
