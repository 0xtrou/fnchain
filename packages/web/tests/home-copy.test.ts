import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { callCredits, demoHeaders, errorCodeCount, fromPrice, isBeta, liveApisOnEveryPlan, MCP_TOOLS, testCredits } from "../lib/home-copy";
import { errorDocs } from "../lib/errors-docs";
import { catalog, plans, tierById } from "../lib/config";
import { catalogStats } from "../lib/catalog-stats";

describe("home copy numbers", () => {
  test("MCP tools match the server", () => {
    const rust = readFileSync(new URL("../../agents/core/src/tools.rs", import.meta.url), "utf8");
    for (const t of MCP_TOOLS) expect(rust.toLowerCase()).toContain(t);
    expect(rust).toContain("exactly four tools");
  });
  test("error codes come from the generated docs", () => {
    expect(errorCodeCount()).toBe(errorDocs.length);
  });
  test("plan price and test credits come from config", () => {
    expect(fromPrice()).toBe(`$${Math.min(...plans.map((p) => p.price_usd_month))}`);
    expect(testCredits()).toBeGreaterThan(0);
  });
  test("live APIs are on every plan only while no live API is in a tier the smallest plan lacks", () => {
    const smallest = plans.reduce((a, b) => (a.tiers_allowed.length <= b.tiers_allowed.length ? a : b));
    const live = new Set(catalogStats().liveIds);
    const outside = catalog.some((a) => live.has(a.id) && !smallest.tiers_allowed.includes(a.credit_tier));
    expect(liveApisOnEveryPlan()).toBe(!outside);
    // The queued EVM APIs are heavy, so they are PRO and MAX only.
    expect(outside).toBe(true);
  });
  test("demo credits and headers", () => {
    expect(callCredits("evm.tx.decode")).toBe(tierById("instant")?.credits ?? "");
    expect(demoHeaders("evm.tx.decode").map(([k]) => k)).toEqual(["X-Request-Id", "X-Credits-Used", "X-Feedback-Url"]);
    expect(isBeta("evm.amm.quote")).toBe(true);
    expect(isBeta("evm.tx.decode")).toBe(false);
  });
});
