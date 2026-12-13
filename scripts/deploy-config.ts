/**
 * Where the deploy config lives (ADR-054). A self-hosted Fnchain keeps its own resource ids, hosts and
 * settings in a config file that is never committed:
 *   --config <path>         on the command line, or
 *   FNCHAIN_DEPLOY_CONFIG   in the environment, or
 *   deploy/local.json       the default (gitignored).
 * deploy/example.json is the documented template with placeholders. Tools that only read the shape
 * (the deploy guard test, the Odoo worker list) fall back to it when there is no local config.
 */
import { existsSync, readFileSync } from 'node:fs';
import { isAbsolute, join, resolve } from 'node:path';

export const ROOT = resolve(import.meta.dir, '..');
export const EXAMPLE_CONFIG = join(ROOT, 'deploy/example.json');
export const LOCAL_CONFIG = join(ROOT, 'deploy/local.json');

/** The config path from `--config <path>`, FNCHAIN_DEPLOY_CONFIG, or deploy/local.json. */
export function configPath(argv: string[] = process.argv.slice(2)): string {
  const i = argv.indexOf('--config');
  const given = i >= 0 ? argv[i + 1] : process.env.FNCHAIN_DEPLOY_CONFIG;
  if (i >= 0 && !given) throw new Error('--config needs a path');
  if (!given) return LOCAL_CONFIG;
  return isAbsolute(given) ? given : resolve(process.cwd(), given);
}

/** The arguments without `--config <path>`. */
export function withoutConfigFlag(argv: string[]): string[] {
  const i = argv.indexOf('--config');
  return i < 0 ? argv : [...argv.slice(0, i), ...argv.slice(i + 2)];
}

/** Read the deploy config. With `fallback`, a missing local config reads deploy/example.json instead. */
export function readDeployConfig<T>(path: string = configPath(), fallback = false): T {
  if (!existsSync(path)) {
    if (fallback) return JSON.parse(readFileSync(EXAMPLE_CONFIG, 'utf8')) as T;
    throw new Error(`no deploy config at ${path}: copy deploy/example.json to deploy/local.json and fill it in (docs/self-host.md)`);
  }
  return JSON.parse(readFileSync(path, 'utf8')) as T;
}

/** The vars every deployment must set: the origins the Workers and the web app link to and check. */
const REQUIRED_VAR = /(^|_)ORIGIN$|^OAUTH_ISSUER$|^MCP_RESOURCE$|^EMAIL_FROM$|^NEXT_PUBLIC_FNCHAIN_(SITE|PLATFORM|API|MCP)_URL$/;
/** Optional origins: empty means the feature is off (the VPS engine host, the toolchain containers, Odoo). */
const OPTIONAL_VAR = new Set(['ENGINE_HOST_ORIGIN', 'EVM_CONTAINERS_ORIGIN', 'ODOO_WEBHOOK_URL']);

interface CheckedWorker {
  name: string;
  domains: string[];
  vars: Record<string, string>;
}

/**
 * What stops a deploy config from being deployed (ADR-054): a domain or value still holding the
 * `YOUR_DOMAIN` token or a `<placeholder>`, or a required origin left empty. Empty when it is ready.
 */
export function configProblems(cfg: { zone?: string; d1: Record<string, string>; kv: Record<string, string>; workers: CheckedWorker[]; web: CheckedWorker }): string[] {
  const out: string[] = [];
  const unset = (v: string) => v.includes('YOUR_DOMAIN') || /<[a-z0-9-]+>/.test(v);
  if (cfg.zone !== undefined && unset(cfg.zone)) out.push('zone: set it to your Cloudflare zone (your domain)');
  for (const [k, v] of [...Object.entries(cfg.d1), ...Object.entries(cfg.kv)]) {
    if (unset(v)) out.push(`${k}: replace ${v} with the id that wrangler printed`);
  }
  for (const w of [...cfg.workers, cfg.web]) {
    for (const d of w.domains) if (unset(d)) out.push(`${w.name}: domain ${d} still holds YOUR_DOMAIN`);
    for (const [k, v] of Object.entries(w.vars)) {
      if (unset(v)) out.push(`${w.name}: ${k} = ${JSON.stringify(v)} still holds YOUR_DOMAIN or a <placeholder>`);
      else if (v.trim() === '' && REQUIRED_VAR.test(k) && !OPTIONAL_VAR.has(k)) out.push(`${w.name}: ${k} is empty; set it to your own origin`);
    }
  }
  return out;
}

/** The vars to deploy: empty optional values are left out, so the Worker sees them as unset. */
export function deployedVars(vars: Record<string, string>): Record<string, string> {
  return Object.fromEntries(Object.entries(vars).filter(([, v]) => v.trim() !== ''));
}
