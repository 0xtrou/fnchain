// What each share card says. renderOg (lib/og.tsx) draws them; the numbers come from the catalog and the
// pricing config, so a card never differs from the page it stands for.
import { catalogStats, isLiveId } from "../catalog-stats";
import { type ApiEntry, plans } from "../config";
import { errorDocs, type ErrorDoc } from "../errors-docs";
import { legalDocs } from "../legal";
import { chainName } from "../labels";
import type { OgCard } from "../og";
import { formatNumber } from "../pricing";
import { SITE_URL } from "../site";

/** The site host shown on a card, from the deploy config (ADR-054). */
const HOST = SITE_URL.replace(/^https?:\/\//, "");

/** Cards of the fixed marketing pages, by path. */
export function ogCard(path: string): OgCard {
  const s = catalogStats();
  switch (path) {
    case "/":
      return {
        eyebrow: "Open-source blockchain APIs",
        title: "On-chain work in one call",
        subtitle: "Decode, build, quote and verify on your own Cloudflare account. No private keys, ever.",
        stats: [
          { value: String(s.live), label: "live APIs" },
          { value: String(s.liveChains.length), label: "chains live" },
          { value: "MIT", label: "licence" },
        ],
        meta: "Self-hosted · HTTP, MCP and CLI",
      };
    case "/pricing":
      return {
        eyebrow: "Pricing",
        title: "Three plans, credits per call",
        subtitle: "A failed call costs nothing. Top-ups never expire.",
        stats: plans.map((p) => ({ value: `$${p.price_usd_month}`, label: `${p.name} · ${formatNumber(p.credits_month)} credits` })),
        meta: `${HOST}/pricing`,
      };
    case "/catalog":
      return {
        eyebrow: "API catalog",
        title: "Every API, live or planned",
        subtitle: "Route, compute tier and credits per call for each.",
        stats: [
          { value: String(s.live), label: "live" },
          { value: String(s.planned), label: "planned" },
          { value: String(s.chains.length), label: "chains" },
        ],
        meta: `${HOST}/catalog`,
      };
    case "/docs":
      return {
        eyebrow: "Documentation",
        title: "Connect an agent",
        subtitle: "One prompt sets up Fnchain in Claude, Codex, ChatGPT and VS Code.",
        chips: ["MCP", "HTTP", "mcpfs", "CLI"],
        meta: `${HOST}/docs`,
      };
    case "/docs/mcp":
      return {
        eyebrow: "Connect",
        title: "Connect with MCP",
        subtitle: "Four tools: search, list actions, read a schema, call an API. Sign in once with OAuth.",
        chips: ["Claude", "Codex", "ChatGPT", "Cursor", "VS Code"],
        meta: `${HOST}/docs/mcp`,
      };
    case "/docs/http":
      return {
        eyebrow: "Connect",
        title: "HTTP and curl",
        subtitle: "Every API is a JSON endpoint. Send an API key, get the output and the credits used.",
        chips: ["POST JSON", "Bearer key", "Versioned"],
        meta: `${HOST}/docs/http`,
      };
    case "/docs/mcpfs":
      return {
        eyebrow: "Connect · Developer preview",
        title: "Mount as a folder",
        subtitle: "mcpfs mounts Fnchain as a read-only folder for agents that work through a shell.",
        chips: ["Linux", "Read-only", "OpenAI mcpfs"],
        meta: `${HOST}/docs/mcpfs`,
      };
    case "/docs/cli":
      return {
        eyebrow: "Connect",
        title: "The Fnchain CLI",
        subtitle: "Find and call APIs, and manage keys, usage, logs and billing from a terminal.",
        chips: ["npm i -g @fnchain/cli", "--json on every command"],
        meta: `${HOST}/docs/cli`,
      };
    case "/docs/self-host":
      return {
        eyebrow: "Self-host",
        title: "Run Fnchain yourself",
        subtitle: "Deploy every Worker to your own Cloudflare account, with an optional VPS engine host.",
        chips: ["Workers Free", "deploy/local.json", "MIT"],
        meta: `${HOST}/docs/self-host`,
      };
    case "/docs/api":
      return {
        eyebrow: "API reference",
        title: "All APIs by chain",
        subtitle: "Input schema, tested example and test request for every live API.",
        stats: [
          { value: String(s.live), label: "live APIs" },
          { value: String(s.planned), label: "planned" },
        ],
        meta: `${HOST}/docs/api`,
      };
    case "/docs/errors":
      return {
        eyebrow: "Reference",
        title: "Error codes",
        subtitle: "Every error is JSON with a code, a fix and a request id. A failed call uses no credits.",
        stats: [{ value: String(errorDocs.length), label: "error codes" }],
        meta: `${HOST}/docs/errors`,
      };
    case "/blog":
      return { eyebrow: "Blog", title: "Notes on building blockchain APIs", subtitle: "Product news, engineering notes and guides. Every example comes from a tested vector.", meta: `${HOST}/blog` };
    default:
      throw new Error(`no share card for ${path}`);
  }
}

/** Card of one API page: its id in mono, its route and its state. */
export function apiCard(api: ApiEntry | undefined, id: string): OgCard {
  return {
    eyebrow: api?.local ? "API reference · CLI tool" : isLiveId(id) ? "API reference · Live" : "API reference · Planned",
    title: id,
    monoTitle: true,
    subtitle: api?.endpoint,
    chips: api ? [chainName(api.chain), api.local ? "Free" : api.credits_per_call ? `${api.credits_per_call} credits a call` : "Quoted per call"] : undefined,
    meta: `${HOST}/docs/api/${id}`,
  };
}

/** Card of one chain's reference page. */
export function chainCard(chain: string): OgCard {
  const name = chain === "multi" ? "Multi-chain" : chainName(chain);
  const all = catalogStats();
  const stat = chain === "multi" ? all.multi : (all.chains.find((c) => c.id === chain) ?? { live: 0, planned: 0 });
  return {
    eyebrow: "API reference",
    title: `${name} APIs`,
    subtitle: "Grouped by what they are used for. Input schema and tested example for each live API.",
    stats: [
      { value: String(stat.live), label: "live" },
      { value: String(stat.planned), label: "planned" },
    ],
    meta: `${HOST}/docs/api/${chain}`,
  };
}

/** Card of one error code. */
export function errorCard(e: ErrorDoc): OgCard {
  return {
    eyebrow: "Error code",
    title: e.code,
    monoTitle: true,
    subtitle: e.title,
    chips: [`HTTP ${e.status}`, e.retryable ? "Retryable" : "Not retryable", "No credits charged"],
    meta: `${HOST}/docs/errors/${e.code}`,
  };
}

/** Card of one legal page. */
export function legalCard(doc: string): OgCard {
  return { eyebrow: "Legal", title: legalDocs[doc]?.title ?? "Legal", subtitle: "Fnchain legal documents.", meta: `${HOST}/legal/${doc}` };
}
