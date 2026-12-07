// llms.txt and llms-full.txt are what an agent reads first: every link in them must resolve to a file the
// site serves or a page of the app, and every count must match the catalog.
import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import path from "node:path";
import { GENERATED, MARKDOWN_FILES } from "../lib/agent-docs";
import { catalogStats } from "../lib/catalog-stats";
import { catalog } from "../lib/config";
import { errorDocs } from "../lib/errors-docs";
import { installPrompt } from "../lib/install-prompt";
import { STATUS_URL } from "../lib/site";

const read = (f: string) => readFileSync(path.join(GENERATED, f), "utf8");
const llms = read("llms.txt");
const full = read("llms-full.txt");
const app = path.join(import.meta.dir, "../app");

/** Files sync-brand.ts copies to public/, by URL path. */
const served = new Set(["/llms.txt", "/llms-full.txt", "/openapi.json", ...MARKDOWN_FILES.map((f) => `/${f.to}`)]);
const ids = new Set(catalog.map((a) => a.id));
const codes = new Set(errorDocs.map((e) => e.code));

/** Whether a page of the app answers this path (dynamic segments checked against their data). */
function page(p: string): boolean {
  const parts = p.split("/").filter(Boolean);
  if (parts[0] === "docs" && parts[1] === "api" && parts[2]) return ids.has(parts[2]) || ["evm", "solana", "ton", "sui", "bitcoin", "multi"].includes(parts[2]);
  if (parts[0] === "docs" && parts[1] === "errors" && parts[2]) return codes.has(parts[2]);
  const dirs = [path.join(app, "(marketing)", ...parts), path.join(app, ...parts), path.join(app, "app", "(shell)", ...parts.slice(1))];
  return dirs.some((d) => existsSync(path.join(d, "page.tsx")));
}

/** Hosts other than the site: the routes their Workers serve. */
const OTHER: Record<string, (p: string) => boolean> = {
  // The bare origin is named as the base URL.
  "api.snapfzz.com": (p) => p === "/" || p === "/v1/search" || p.startsWith("/v1/evm/") || p.startsWith("/v1/jobs"),
  "mcp.snapfzz.com": (p) => p === "/mcp",
  "platform.snapfzz.com": (p) => page(p),
  // The public status page, run by UptimeRobot (DEC-074): exactly the one page STATUS_URL names.
  "stats.uptimerobot.com": (p) => p === new URL(STATUS_URL).pathname,
};

function links(text: string): string[] {
  const md = [...text.matchAll(/\]\((https:\/\/[^)\s]+)\)/g)].map((m) => m[1]!);
  const bare = [...text.matchAll(/(?<![(\w])https:\/\/[a-z.]*snapfzz\.com[^\s`'")<,;]*/g)].map((m) => m[0]);
  return [...new Set([...md, ...bare].map((u) => u.replace(/[.:]+$/, "")))];
}

function resolves(u: string): boolean {
  const url = new URL(u.replace(/\{[^}]*\}/g, "x"));
  if (url.host === "snapfzz.com") return served.has(url.pathname) || page(url.pathname);
  return OTHER[url.host]?.(url.pathname) ?? false;
}

describe("llms.txt", () => {
  test("follows llmstxt.org: H1, summary blockquote, link sections, Optional last", () => {
    const lines = llms.split("\n");
    expect(lines[0]).toBe("# Snapfzz");
    expect(lines.find((l) => l.startsWith("> "))).toBeDefined();
    const h2 = lines.filter((l) => l.startsWith("## "));
    expect(h2.at(-1)).toBe("## Optional");
    expect(llms).toMatch(/^- \[[^\]]+\]\(https:\/\/[^)]+\): .+/m);
  });
  test("carries what an agent needs to start", () => {
    for (const s of ["Authorization: Bearer", "https://api.snapfzz.com", "https://mcp.snapfzz.com/mcp", "claude mcp add", "codex mcp add", "mcp.json", "npm install -g @snapfzz/cli", "snapfzz auth login", "SNAPFZZ_API_KEY", "Snapfzz-Version", "retryable", "Retry-After", "pay_url", "A failed call costs nothing", "rate_limited", "/v1/jobs/", "snapfzz jackpot spin", "unsigned", "private keys", "/v1/search", "llms-full.txt", "openapi.json"]) {
      expect(llms).toContain(s);
    }
  });
  test("every link resolves, in llms.txt and llms-full.txt", () => {
    const bad = [...links(llms), ...links(full)].filter((u) => !resolves(u));
    expect(bad).toEqual([]);
  });
  test("relative links between the served Markdown pages resolve", () => {
    const bad: string[] = [];
    for (const f of MARKDOWN_FILES.filter((x) => x.to.endsWith(".md"))) {
      for (const m of read(f.from).matchAll(/\]\(([^)#\s]+\.md)\)/g)) {
        if (m[1]!.startsWith("http")) continue;
        const target = path.posix.normalize(path.posix.join(path.posix.dirname(`/${f.to}`), m[1]!));
        if (!served.has(target)) bad.push(`${f.to} -> ${m[1]}`);
      }
    }
    expect(bad).toEqual([]);
  });
  test("counts match the catalog", () => {
    const live = catalogStats().liveIds.length;
    const local = catalog.filter((a) => a.local).length;
    expect(llms).toContain(`${live} live APIs and ${local} free local tools`);
    expect(llms).toContain(`## Live APIs (${live})`);
    const section = llms.split("## Live APIs")[1]!.split("\n## ")[0]!;
    expect(section.split("\n").filter((l) => l.startsWith("- [")).length).toBe(live);
    expect(full).toContain(`## API reference (${live} live APIs)`);
  });
});

describe("install prompt", () => {
  const p = installPrompt();
  test("names the server, the transport, the key fallback and where to read more", () => {
    for (const s of ["https://mcp.snapfzz.com/mcp", "streamable HTTP", "claude mcp add", "codex mcp add", "SNAPFZZ_API_KEY", "llms.txt", "list_resources"]) expect(p).toContain(s);
  });
  test("every link in it resolves", () => {
    expect(links(p).filter((u) => !resolves(u))).toEqual([]);
  });
});
