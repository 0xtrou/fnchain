// Numbers and names the landing page quotes. Each one is read from config, the catalog or generated docs,
// so copy never drifts from the product (ADR-010, ADR-020). Credit amounts stay strings (ADR-029).
import apisJson from "@snapfzz-api/catalog/apis.json";
import { catalog, plans, testMode, tierById } from "./config";
import { errorDocs } from "./errors-docs";
import { catalogStats } from "./catalog-stats";
import { formatUsd } from "./pricing";
import { API_URL } from "./site";

/** The tools of the MCP server, in the order an agent uses them (packages/agents/core/src/tools.rs). */
export const MCP_TOOLS = ["list_resources", "list_resource_actions", "get_resource_action_schema", "invoke_resource_action"] as const;

export function errorCodeCount(): number {
  return errorDocs.length;
}

/** The lowest monthly plan price, "$29". Sales are shown on the plan cards, not here. */
export function fromPrice(): string {
  return formatUsd(Math.min(...plans.map((p) => p.price_usd_month)) * 100, { whole: true });
}

/** Credits a test key gets each month. */
export function testCredits(): number {
  return testMode.credits_month;
}

/** True when every plan allows the credit tier of every live API. */
export function liveApisOnEveryPlan(now = new Date()): boolean {
  const live = new Set(catalogStats(now).liveIds);
  return catalog.filter((a) => live.has(a.id)).every((a) => plans.every((p) => p.tiers_allowed.includes(a.credit_tier)));
}

/** Credits one call to an API costs, as the credit string of its tier ("0.001"). */
export function callCredits(apiId: string): string {
  const api = catalog.find((a) => a.id === apiId);
  return (api && tierById(api.credit_tier)?.credits) || "0";
}

/** The headers the gateway adds to every response (packages/gateway/core/src/meta.rs, ADR-026). Ids and tokens are elided. */
export function demoHeaders(apiId: string): [string, string][] {
  return [
    ["X-Request-Id", "req_…"],
    ["X-Credits-Used", callCredits(apiId)],
    ["X-Feedback-Url", `${API_URL}/v1/feedback/fb.…`],
  ];
}

/** True when the newest live version of an API is a beta. */
export function isBeta(apiId: string): boolean {
  const api = (apisJson.apis as { id: string; versions?: { major: number; status: string }[] }[]).find((a) => a.id === apiId);
  const newest = [...(api?.versions ?? [])].sort((a, b) => b.major - a.major)[0];
  return newest?.status === "beta";
}
