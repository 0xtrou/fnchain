// How analytics treats each route (DEC-073, ADR-050). Paths only: hosts do not matter, because both
// snapfzz.com and platform.snapfzz.com serve the same app.

const under = (path: string, prefixes: readonly string[]) => prefixes.some((p) => path === p || path.startsWith(`${p}/`));

/** Sign-in, magic link, OAuth consent, device approval, pay links, approvals: a bare pageview and nothing else. */
export const SENSITIVE_PREFIXES = ["/signin", "/auth", "/oauth", "/device", "/pay", "/mock", "/app/approvals"] as const;
/** The signed-in product: no autocapture and no replay, only the explicit events. */
export const APP_PREFIXES = ["/app", "/account"] as const;
/** Public pages whose clicks may keep their visible text. Elsewhere autocapture keeps only the element type. */
export const TEXT_OK_PREFIXES = ["/pricing", "/blog", "/legal", "/status", "/catalog", "/docs/mcp", "/docs/mcpfs", "/docs/cli", "/docs/http", "/docs/errors"] as const;
/** Public pages that are never recorded: the API playground and the reference it sits in. */
export const NO_REPLAY_PREFIXES = ["/docs/api"] as const;

export type RouteClass = "sensitive" | "app" | "public";

export function routeClass(path: string): RouteClass {
  if (under(path, SENSITIVE_PREFIXES)) return "sensitive";
  if (under(path, APP_PREFIXES)) return "app";
  return "public";
}

/** Autocapture may keep an element's text here. */
export const textAllowed = (path: string): boolean => path === "/" || path === "/docs" || under(path, TEXT_OK_PREFIXES);

/** Session replay may run here, once a visitor has accepted. Only public pages, never the playground. */
export const replayAllowed = (path: string): boolean => routeClass(path) === "public" && !under(path, NO_REPLAY_PREFIXES);

/** Elements a replay never shows: code, the playground, anything marked. Inputs are masked as well. */
export const REPLAY_BLOCK_SELECTOR = "pre, code, .code, .code-wrap, .snapfzz-scalar, .install-prompt, [data-ph-block]";
