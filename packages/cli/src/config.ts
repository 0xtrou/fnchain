// Where the CLI talks to. Production by default; each origin can be pointed elsewhere with an env var
// (the same names the web app uses, console-api.md §1), or all of them at the local stack with
// SNAPFZZ_ENV=local.

export type Origins = { site: string; web: string; auth: string; billing: string; read: string; api: string; mcp: string };

// From deploy/production.json.
const PROD: Origins = {
  site: "https://snapfzz.com",
  web: "https://platform.snapfzz.com",
  auth: "https://auth.snapfzz.com",
  billing: "https://billing.snapfzz.com",
  read: "https://usage.snapfzz.com",
  api: "https://api.snapfzz.com",
  mcp: "https://mcp.snapfzz.com/mcp",
};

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
  site: "SNAPFZZ_SITE_ORIGIN",
  web: "SNAPFZZ_WEB_ORIGIN",
  auth: "SNAPFZZ_AUTH_ORIGIN",
  billing: "SNAPFZZ_BILLING_ORIGIN",
  read: "SNAPFZZ_READ_ORIGIN",
  api: "SNAPFZZ_API_ORIGIN",
  mcp: "SNAPFZZ_MCP_URL",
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
  const base = env.SNAPFZZ_ENV === "local" ? LOCAL : PROD;
  const out = { ...base };
  for (const k of Object.keys(VARS) as (keyof Origins)[]) {
    const v = env[VARS[k]];
    if (v) out[k] = clean(v, VARS[k]);
  }
  return out;
}

/**
 * Origins changed by env var to a host that is neither Snapfzz nor this machine. The CLI still uses
 * them (staging, a proxy), but says so on every run: the sign-in token is sent to those hosts.
 */
export function foreign(o: Origins, env: NodeJS.ProcessEnv = process.env): { name: string; host: string }[] {
  const ours = (h: string) => h === "snapfzz.com" || h.endsWith(".snapfzz.com") || h === "127.0.0.1" || h === "localhost" || h === "[::1]";
  return (Object.keys(VARS) as (keyof Origins)[])
    .filter((k) => env[VARS[k]] && !ours(new URL(o[k]).hostname))
    .map((k) => ({ name: VARS[k], host: new URL(o[k]).host }));
}

/** The keychain account for these origins, so local and production sign-ins never mix. */
export function profile(o: Origins): string {
  const host = new URL(o.auth).host.replace(/[^A-Za-z0-9.-]/g, "-");
  return `token@${host}`;
}

/** The public uptime page, run by UptimeRobot (DEC-074). Not an origin the CLI calls: it only prints it. */
export const STATUS_PAGE = "https://stats.uptimerobot.com/xfs3ddVM46";

export const CLIENT_ID = "snapfzz-cli";
export const SCOPES = "apis usage console";
