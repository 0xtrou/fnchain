// The generated Markdown reference the site serves for agents (llms.txt links to it), as
// { from: path in packages/docs/generated, to: path under public/ }. scripts/sync-brand.ts copies them;
// tests/agent-docs.test.ts checks that every link in llms.txt and llms-full.txt resolves to one of
// them or to a page of the app.
import { readdirSync } from "node:fs";
import path from "node:path";

export const GENERATED = path.join(import.meta.dir, "../../docs/generated");

function walk(dir: string, rel = ""): string[] {
  return readdirSync(path.join(dir, rel), { withFileTypes: true }).flatMap((e) => {
    const r = rel ? `${rel}/${e.name}` : e.name;
    return e.isDirectory() ? walk(dir, r) : [r];
  });
}

const md = (dir: string) => walk(GENERATED, dir).filter((f) => f.endsWith(".md"));

export const MARKDOWN_FILES: { from: string; to: string }[] = [
  ...[...md("apis"), ...md("local"), ...md("errors")].map((f) => ({ from: f, to: `docs/${f}` })),
  { from: "pricing.md", to: "docs/pricing.md" },
  { from: "errors.json", to: "docs/errors.json" },
];
