// The words of every public page for search and answer engines: title, meta description, a short summary a
// language model can quote, and the card drawn for sharing. One place, so pages, sitemap, Open Graph images and
// tests read the same text. Numbers come from the catalog and the pricing config (ADR-010), never from here.
import type { Metadata } from "next";
import apisJson from "@fnchain/catalog/apis.json";
import { catalogStats } from "../catalog-stats";
import { type ApiEntry, jackpot, plans, tiers } from "../config";
import { errorDocs, type ErrorDoc } from "../errors-docs";
import { chainName, tierName } from "../labels";
import { formatNumber } from "../pricing";
import { LAUNCH_DATE, PAGE_UPDATED, PLATFORM_PATHS } from "./dates";
import { MAX_DESCRIPTION, pageMetadata, SITE_DESCRIPTION } from "./metadata";

export type SeoPage = {
  path: string;
  /** Title without the site name; the home page sets its own. */
  title: string;
  description: string;
  /** Two sentences at the top of the page that name Fnchain, say what the page is and give the numbers. */
  summary: string;
  /** Last substantive change, ISO day. */
  updated: string;
};

/** "a, b and c": numbers with thousands separators stay whole. */
const join = (parts: string[]): string => (parts.length < 2 ? (parts[0] ?? "") : `${parts.slice(0, -1).join(", ")} and ${parts.at(-1)}`);
const fixedPlans = (): string => join(plans.map((p) => `${p.name} $${p.price_usd_month}`));
const planCredits = (): string => join(plans.map((p) => formatNumber(p.credits_month)));
const prizeRange = (): { min: number; max: number } => {
  const c = jackpot.prizes.map((p) => p.credits);
  return { min: Math.min(...c), max: Math.max(...c) };
};
const tierRange = (): { low: string; high: string } => {
  const priced = tiers.filter((t) => t.credits !== null).map((t) => Number(t.credits));
  return { low: String(Math.min(...priced)), high: String(Math.max(...priced)) };
};

/** Fit a description into the length search results show: add each part that fits, in order of importance. */
export function fitDescription(parts: string[]): string {
  let out = "";
  for (const p of parts) {
    const next = out ? `${out} ${p}` : p;
    if (next.length <= MAX_DESCRIPTION) out = next;
  }
  return out;
}

export const SITE_SUMMARY = (): string => {
  const s = catalogStats();
  return `Fnchain is an open-source toolkit of functional blockchain APIs that you host yourself. Each takes one JSON input and returns one JSON output. ${s.live} APIs are live on ${join(s.liveChains.map((c) => c.name))}, over HTTP, MCP and a CLI.`;
};

/** Every fixed public page. Dynamic pages (one API, one error code, one post) have their own builders below. */
export function seoPages(): SeoPage[] {
  const s = catalogStats();
  const chains = join(s.liveChains.map((c) => c.name));
  const { min, max } = prizeRange();
  const tr = tierRange();
  const pot = jackpot.pots[0]?.credits ?? 0;
  const at = (path: string): string => PAGE_UPDATED[path] ?? "";
  return [
    { path: "/", title: "Fnchain: open-source functional blockchain APIs", description: SITE_DESCRIPTION, summary: SITE_SUMMARY(), updated: at("/") },
    {
      path: "/pricing",
      title: "Pricing",
      description: fitDescription([
        `Fnchain pricing: ${fixedPlans()} a month with ${planCredits()} credits, perks and draws.`,
        "A failed call costs nothing.",
      ]),
      summary: `Fnchain has three plans: ${fixedPlans()} a month, with ${planCredits()} credits. One credit is $0.01. A call costs ${tr.low} to ${tr.high} credits, and a failed call costs nothing.`,
      updated: at("/pricing"),
    },
    {
      path: "/catalog",
      title: "API catalog",
      description: fitDescription([
        `Every Fnchain blockchain API: ${s.live} live on ${chains} and ${s.planned} planned for ${join(s.buildingChains.map((c) => c.name))}.`,
        "Route, compute tier and credits per call for each.",
      ]),
      summary: `The Fnchain catalog lists ${s.total} blockchain APIs: ${s.live} live on ${chains} and ${s.planned} planned. Each takes an input and returns an output, and credits are charged only when a call succeeds.`,
      updated: at("/catalog"),
    },
    {
      path: "/docs",
      title: "Connect an agent",
      description: fitDescription([
        "Connect an agent or app to Fnchain with MCP, HTTP, mcpfs or the CLI.",
        "One prompt adds the MCP server to Claude, Codex, ChatGPT, VS Code and other clients.",
        `All four ways use the same ${s.live} live APIs and credits.`,
      ]),
      summary: `Fnchain connects four ways: MCP for AI agents, HTTP for backends and scripts, mcpfs for shell agents on Linux, and a CLI for terminals. All four use the same ${s.live} live APIs, credits and error codes.`,
      updated: at("/docs"),
    },
    {
      path: "/docs/mcp",
      title: "Connect with MCP",
      description: fitDescription([
        "Add the Fnchain MCP server to Claude, Claude Code, Codex, ChatGPT, Cursor, Gemini CLI or VS Code.",
        "Sign in once with OAuth. Four tools find and call any API.",
      ]),
      summary: `The Fnchain MCP server of your deployment gives an agent four tools: search the catalog, list an API's actions, read its schema and call it. It works with ${s.live} live APIs and signs in with OAuth.`,
      updated: at("/docs/mcp"),
    },
    {
      path: "/docs/http",
      title: "HTTP and curl",
      description: fitDescription([
        "Call any Fnchain API as a plain JSON endpoint with curl or any HTTP client.",
        "Send an API key as a Bearer token. Credits used come back in a header.",
      ]),
      summary: "Every Fnchain API is a JSON endpoint on your deployment's API host. Send an API key as a Bearer token, pin a major version with a header, and read credits used from the response headers.",
      updated: at("/docs/http"),
    },
    {
      path: "/docs/mcpfs",
      title: "Mount as a folder (mcpfs)",
      description: fitDescription([
        "Mount the Fnchain MCP server as a read-only folder on Linux with OpenAI's mcpfs.",
        "API pages become files and tools become shell commands. Developer preview.",
      ]),
      summary: "mcpfs mounts the Fnchain MCP server as a read-only folder on Linux. API pages are files and tools are shell commands, so an agent that only has a shell can use Fnchain. It is a developer preview.",
      updated: at("/docs/mcpfs"),
    },
    {
      path: "/docs/cli",
      title: "CLI",
      description: fitDescription([
        "The Fnchain CLI finds and calls APIs, and manages keys, connected apps, usage, logs and billing from a terminal.",
        "Sign in with a one-time code.",
      ]),
      summary: "The Fnchain CLI is installed with npm. It searches and calls APIs, runs free local tools, and manages keys, usage, logs and billing. Sign-in uses a one-time code, and every command can print JSON.",
      updated: at("/docs/cli"),
    },
    {
      path: "/docs/self-host",
      title: "Self-host",
      description: fitDescription([
        "Run Fnchain on your own Cloudflare account: the deploy config, secrets, D1, KV and R2 setup, the optional VPS engine host, and the local stack.",
        "MIT licensed.",
      ]),
      summary: "Fnchain is source-only: there is no hosted service. You deploy every Worker and the web app to your own Cloudflare account from one config file, and run the heavier engines on a VPS if you want them.",
      updated: at("/docs/self-host"),
    },
    {
      path: "/docs/api",
      title: "API reference",
      description: fitDescription([
        `Reference for ${s.live} live Fnchain APIs on ${chains} and across chains, with ${s.planned} more planned.`,
        "Each has a schema, a tested example and a test request.",
      ]),
      summary: `The Fnchain API reference covers ${s.live} live APIs on ${chains} and across chains, grouped by chain and by use. Each live API has an input schema, a tested example and a test request.`,
      updated: at("/docs/api"),
    },
    {
      path: "/docs/errors",
      title: "Error codes",
      description: fitDescription([
        `All ${errorDocs.length} Fnchain error codes with their HTTP status, whether to retry and how to fix each one.`,
        "Every error is JSON with a code, a fix and a request id.",
      ]),
      summary: `Fnchain returns every error as JSON with a type, a code, a fix and a request id. There are ${errorDocs.length} codes, each with its HTTP status and whether to retry. A failed call uses no credits.`,
      updated: at("/docs/errors"),
    },
    {
      path: "/blog",
      title: "Blog",
      description: fitDescription([
        "Product news, engineering notes and guides to the Fnchain functional blockchain APIs.",
        "Every example comes from a tested vector, and every post lists sources.",
      ]),
      summary: "The Fnchain blog has product news, engineering notes and guides to the functional blockchain APIs. Every example comes from a tested vector.",
      updated: at("/blog"),
    },
    {
      path: "/jackpot",
      title: "Free jackpot",
      description: fitDescription([
        `Spin the Fnchain free jackpot and win ${formatNumber(min)} to ${formatNumber(max)} free credits on every spin.`,
        `${jackpot.pots.map((p) => `${p.name} pot ${formatNumber(p.credits)} credits`).join(", ")}. No card needed.`,
      ]),
      summary: `The Fnchain free jackpot gives away free API credits. Every spin wins ${formatNumber(min)} to ${formatNumber(max)} credits, from a pot of ${formatNumber(pot)} credits for people on the web and another for agents using the CLI.`,
      updated: at("/jackpot"),
    },
  ];
}

export function seoPage(path: string): SeoPage {
  const page = seoPages().find((p) => p.path === path);
  if (!page) throw new Error(`no SEO entry for ${path}`);
  return page;
}

/** Metadata of a fixed page from its entry; `extra` overrides, for example `absoluteTitle` on the home page. */
export function metaFor(path: string, extra: Partial<Parameters<typeof pageMetadata>[0]> = {}): Metadata {
  const p = seoPage(path);
  return pageMetadata({ title: p.title, description: p.description, path: p.path, host: PLATFORM_PATHS.includes(p.path) ? "platform" : "site", ...extra });
}

/** First and last release day of an API, from the catalog; the launch day when it has no release yet. */
export function apiDates(id: string): { published: string; modified: string } {
  const entry = (apisJson.apis as { id: string; versions?: { released_at: string }[] }[]).find((a) => a.id === id);
  const days = (entry?.versions ?? []).map((v) => v.released_at).sort();
  return { published: days[0] ?? LAUNCH_DATE, modified: days.at(-1) ?? LAUNCH_DATE };
}

/** Description of one API reference page. */
export function apiDescription(api: ApiEntry, live: boolean): string {
  const state = api.local ? "free CLI tool" : live ? "live API" : "planned API";
  const credits = api.local ? "Free" : api.credits_per_call ? `${api.credits_per_call} credits a call` : "Quoted per call";
  return fitDescription([
    `${api.id} is a ${chainName(api.chain)} ${state}: ${api.name}.`,
    `${api.endpoint}, ${tierName(api.credit_tier).toLowerCase()} tier, ${credits}.`,
    live || api.local ? "Input schema, tested example and errors." : "See the catalog for status.",
    "Part of the Fnchain functional blockchain APIs.",
    "Failed calls cost nothing.",
    "Failed calls are free.",
    "Free on failure.",
  ]);
}

/** Description of one chain's reference page. */
export function chainDescription(name: string, liveCount: number, planned: number): string {
  return fitDescription([
    `${liveCount} live and ${planned} planned ${name} APIs from Fnchain, grouped by what they are used for.`,
    "Each live API has an input schema, a tested example and a test request.",
    "Failed calls cost nothing.",
  ]);
}

/** Description of one error code's page. */
export function errorDescription(e: ErrorDoc): string {
  return fitDescription([
    `Fnchain error ${e.code}: ${e.title}. HTTP ${e.status}, ${e.retryable ? "retryable" : "not retryable"}.`,
    `Fix: ${e.fix}`,
    "Every Fnchain error is JSON with a code, a fix and a request id.",
    "Part of the Fnchain error reference.",
    "Failed calls use no credits.",
    "Failed calls are free.",
    "Free on failure.",
  ]);
}
