// Where the CLI talks to. Fnchain is self-hosted (ADR-054) and has no public service, so there is no
// built-in host: point the CLI at your deployment with the env vars below (the same names the web app
// uses, console-api.md §1). Unset, every origin is the local stack (bun scripts/dev.ts).

export type Origins = { site: string; web: string; auth: string; billing: string; read: string; api: string; mcp: string };

const LOCAL: Origins = {
  site: "http://127.0.0.1:3000",
  web: "http://127.0.0.1:3000",
  auth: "http://127.0.0.1:8788",
  billing: "http://127.0.0.1:8789",
  read: "http://127.0.0.1:8790",
  api: "http://127.0.0.1:8787",
  mcp: "http://127.0.0.1:8792/mcp",
};

const VARS: Record<keyof Origins, string> = {
  site: "FNCHAIN_SITE_ORIGIN",
  web: "FNCHAIN_WEB_ORIGIN",
  auth: "FNCHAIN_AUTH_ORIGIN",
  billing: "FNCHAIN_BILLING_ORIGIN",
  read: "FNCHAIN_READ_ORIGIN",
  api: "FNCHAIN_API_ORIGIN",
  mcp: "FNCHAIN_MCP_URL",
};

function clean(url: string, name: string): string {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    throw new Error(`${name} is not a URL.`);
  }
  const local = u.hostname === "127.0.0.1" || u.hostname === "localhost" || u.hostname === "[::1]";
  if (u.protocol !== "https:" && !(u.protocol === "http:" && local)) throw new Error(`${name} must use https (http only for 127.0.0.1 or localhost).`);
  return url.replace(/\/+$/, "");
}

export function origins(env: NodeJS.ProcessEnv = process.env): Origins {
  const out = { ...LOCAL };
  for (const k of Object.keys(VARS) as (keyof Origins)[]) {
    const v = env[VARS[k]];
    if (v) out[k] = clean(v, VARS[k]);
  }
  return out;
}

/**
 * Origins changed by env var to a host outside the deployment's own domain (the site host, without
 * `www.`) and outside this machine. The CLI still uses them (a proxy), but says so on every run: the
 * sign-in token is sent to those hosts.
 */
export function foreign(o: Origins, env: NodeJS.ProcessEnv = process.env): { name: string; host: string }[] {
  const site = new URL(o.site).hostname.replace(/^www\./, "");
  const ours = (h: string) => h === site || h.endsWith(`.${site}`) || h === "127.0.0.1" || h === "localhost" || h === "[::1]";
  return (Object.keys(VARS) as (keyof Origins)[])
    .filter((k) => env[VARS[k]] && !ours(new URL(o[k]).hostname))
    .map((k) => ({ name: VARS[k], host: new URL(o[k]).host }));
}

/** The keychain account for these origins, so local and production sign-ins never mix. */
export function profile(o: Origins): string {
  const host = new URL(o.auth).host.replace(/[^A-Za-z0-9.-]/g, "-");
  return `token@${host}`;
}

/** The deployment's public uptime page, if it has one (FNCHAIN_STATUS_URL). Not an origin the CLI calls: it only prints it. */
export function statusPage(env: NodeJS.ProcessEnv = process.env): string | null {
  return env.FNCHAIN_STATUS_URL || null;
}

export const CLIENT_ID = "fnchain-cli";
export const SCOPES = "apis usage console";
