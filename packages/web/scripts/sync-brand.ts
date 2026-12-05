// Copies the brand marks from packages/design-system into public/brand so Next can serve them.
// public/brand is gitignored: the design-system package stays the single source.
import { cpSync, mkdirSync } from "node:fs";
import path from "node:path";

const src = path.join(import.meta.dir, "../../design-system/brand");
const dest = path.join(import.meta.dir, "../public/brand");
mkdirSync(dest, { recursive: true });
for (const file of ["snapfzz-api.svg", "snapfzz-api-32.png", "snapfzz-api-180.png", "snapfzz-api-512.png"]) {
  cpSync(path.join(src, file), path.join(dest, file));
}

// Generated reference files served as-is (ADR-020): llms.txt for LLM search, openapi.json for tools.
const gen = path.join(import.meta.dir, "../../docs/generated");
for (const file of ["llms.txt", "openapi.json"]) {
  cpSync(path.join(gen, file), path.join(import.meta.dir, "../public", file));
}
