// The product events the web app sends (DEC-073). This list is the only way to name a custom event:
// `track` takes a name from it, and `before_send` drops any other custom event and any property the
// list does not declare. Values are coarse: short ids, tiers and counts. Never an email, a key, an
// address, a hash, a query text or a request body.

export type EventProps = {
  sign_up: Record<string, never>;
  sign_in: Record<string, never>;
  /** The key itself is never sent: only whether it is a live or a test key. */
  api_key_created: { mode: "live" | "test" };
  plan_checkout_started: { plan_id: string; billing: "month" | "year" };
  plan_changed: { plan_id: string; from_plan_id: string };
  topup_started: Record<string, never>;
  /** The prize tier (rarity id), not the amount or the account. */
  jackpot_spin: { prize_tier: string };
  draw_pulled: { count: number; best_tier: string };
  /** The length of the query and the number of results. The text only when it is an API id. */
  docs_search: { query_length: number; result_count: number; api_id?: string };
  install_prompt_copied: Record<string, never>;
  mcp_setup_copied: Record<string, never>;
  cli_command_copied: Record<string, never>;
};

export type EventName = keyof EventProps;
export type CopyEvent = "install_prompt_copied" | "mcp_setup_copied" | "cli_command_copied";

/** Declared properties per event. Anything else is removed before an event leaves the browser. */
export const EVENT_PROPS: { readonly [E in EventName]: readonly (keyof EventProps[E] & string)[] } = {
  sign_up: [],
  sign_in: [],
  api_key_created: ["mode"],
  plan_checkout_started: ["plan_id", "billing"],
  plan_changed: ["plan_id", "from_plan_id"],
  topup_started: [],
  jackpot_spin: ["prize_tier"],
  draw_pulled: ["count", "best_tier"],
  docs_search: ["query_length", "result_count", "api_id"],
  install_prompt_copied: [],
  mcp_setup_copied: [],
  cli_command_copied: [],
};

/** PostHog's own events we allow. Everything else that is not in EVENT_PROPS is dropped. */
export const BUILTIN_EVENTS: ReadonlySet<string> = new Set(["$pageview", "$autocapture", "$rageclick", "$identify", "$set", "$snapshot"]);

export const isEventName = (name: string): name is EventName => Object.prototype.hasOwnProperty.call(EVENT_PROPS, name);

/** An API id from the catalog shape `<chain>.<area>.<action>`. */
export const API_ID = /^(?:evm|solana|ton|sui|bitcoin|util)\.[a-z0-9_]{1,40}\.[a-z0-9_]{1,40}$/;

/** A value we accept on a custom event: a short lower-case id, or a small whole number. */
const COARSE = /^[a-z0-9][a-z0-9_.-]{0,63}$/;
export const isCoarseValue = (v: unknown): boolean =>
  (typeof v === "string" && COARSE.test(v)) || (typeof v === "number" && Number.isInteger(v) && v >= 0 && v <= 1_000_000_000);

/** Keep only the declared, coarse properties of a custom event. */
export function allowedProps(name: EventName, props: Record<string, unknown>): Record<string, string | number> {
  const out: Record<string, string | number> = {};
  for (const k of EVENT_PROPS[name] as readonly string[]) {
    const v = props[k];
    if (v !== undefined && isCoarseValue(v)) out[k] = v as string | number;
  }
  return out;
}

/** The properties of a docs search: never the query text, unless the query is an API id. */
export function docsSearchProps(query: string, resultCount: number): EventProps["docs_search"] {
  const q = query.trim().toLowerCase();
  const props: EventProps["docs_search"] = { query_length: q.length, result_count: resultCount };
  if (API_ID.test(q)) props.api_id = q;
  return props;
}

/** Which copy event a copy button on this page sends, if any. Keys, curl examples and the rest send nothing. */
export function copyEventFor(pathname: string): CopyEvent | null {
  if (/^\/docs\/(?:mcp|mcpfs)(?:\/|$)/.test(pathname) || pathname === "/app/connections") return "mcp_setup_copied";
  if (/^\/docs\/cli(?:\/|$)/.test(pathname) || pathname === "/jackpot") return "cli_command_copied";
  return null;
}
