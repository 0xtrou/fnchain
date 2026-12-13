/**
 * Deploy a Fnchain instance to your own Cloudflare account (DEC-034, ADR-054). Usage:
 *   bun scripts/deploy.ts            build, migrate, set missing secrets, deploy every Worker and the web app
 *   bun scripts/deploy.ts migrate    only apply D1 migrations
 *   bun scripts/deploy.ts storage    only apply R2 lifecycle rules (r2_expire_days, r2_expire_prefix; DEC-040, DEC-066)
 *   bun scripts/deploy.ts secrets    only set missing secrets on every Worker
 *   bun scripts/deploy.ts rotate NAME  new value for one platform secret, set on every Worker that uses it
 *   bun scripts/deploy.ts <name>...  only these Workers (e.g. fnchain-gateway-gateway)
 *   --config <path>                  any of the above with another deploy config
 *
 * Needs CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID. Settings and resource ids come from the deploy
 * config: deploy/local.json by default (gitignored; start from deploy/example.json), or --config <path>,
 * or FNCHAIN_DEPLOY_CONFIG. `billing.enabled` (default false) sets BILLING_ENABLED on every Worker and
 * NEXT_PUBLIC_FNCHAIN_BILLING on the web app. Generated configs go to .deploy/ (gitignored). See docs/self-host.md.
 *
 * Secrets: a platform secret (INTERNAL_SECRET, SESSION_SECRET, KEY_PEPPER, FEEDBACK_SECRET,
 * FNCHAIN_ADMIN_TOKEN, SECURITY_INGEST_SECRET) is set on a Worker only when that Worker does not have it yet. Values are
 * generated once into .deploy/secrets.json; keep a copy in a password manager. A value is
 * generated only while no Worker has that secret: if the file is lost, it is never refilled with
 * values that differ from the deployed ones (restore it, or `rotate` the secret). KEY_PEPPER cannot be
 * rotated, because every API key hash depends on it.
 */
import { spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { randomBytes } from 'node:crypto';
import { basename, join } from 'node:path';
import { databaseOf } from './d1-databases';
import { ROOT, configPath, configProblems, deployedVars, readDeployConfig, withoutConfigFlag } from './deploy-config';
import { assertProduction } from './deploy-guard';

const OUT = join(ROOT, '.deploy');
const SECRETS_FILE = join(OUT, 'secrets.json');

interface WorkerCfg {
  name: string;
  dir: string;
  domains: string[];
  vars: Record<string, string>;
  secrets?: string[];
  provided?: string[];
  from_env?: Record<string, string>;
}
interface Cfg {
  /** Billing, plans, checkout and the jackpot (ADR-054). Off when missing. */
  billing?: { enabled?: boolean };
  d1: Record<string, string>;
  kv: Record<string, string>;
  r2_expire_days?: Record<string, number>;
  /** Expiry for one prefix of a bucket: raw event batches `raw/` (DEC-040) and the per-account log objects `acc_` (every account id starts with it, DEC-066). */
  r2_expire_prefix?: Record<string, Record<string, number>>;
  workers: WorkerCfg[];
  /** `secrets`: platform secrets the web app needs (SECURITY_INGEST_SECRET for the edge guard, ADR-033). */
  web: { name: string; dir: string; domains: string[]; vars: Record<string, string>; secrets?: string[] };
}

const CONFIG = configPath();
const CONFIG_NAME = basename(CONFIG);
const cfg: Cfg = readDeployConfig<Cfg>(CONFIG);

/** `billing.enabled` reaches every Worker as BILLING_ENABLED and the web build as NEXT_PUBLIC_FNCHAIN_BILLING. */
function applyBilling(c: Cfg): void {
  const on = c.billing?.enabled === true ? '1' : '0';
  for (const w of c.workers) w.vars.BILLING_ENABLED = on;
  c.web.vars.NEXT_PUBLIC_FNCHAIN_BILLING = on;
}

/** Nothing is built or deployed while the config still holds YOUR_DOMAIN, a <placeholder> or an empty required origin. */
function assertReady(c: Cfg): void {
  const problems = configProblems(c);
  if (problems.length) {
    throw new Error(`${CONFIG_NAME} is not ready to deploy (docs/self-host.md):\n${problems.map((p) => `  - ${p}`).join('\n')}`);
  }
  for (const w of [...c.workers, c.web]) w.vars = deployedVars(w.vars);
}
applyBilling(cfg);
const log = (m: string) => console.log(`[deploy] ${m}`);

function run(cmd: string[], cwd: string, input?: string, extraEnv: Record<string, string> = {}): string {
  const r = spawnSync(cmd[0], cmd.slice(1), {
    cwd,
    input,
    encoding: 'utf8',
    env: { ...process.env, ...extraEnv, WRANGLER_SEND_METRICS: 'false' },
    maxBuffer: 64 * 1024 * 1024,
  });
  if (r.status !== 0) throw new Error(`${cmd.join(' ')} failed in ${cwd}:\n${r.stdout}${r.stderr}`);
  return r.stdout;
}
const wrangler = (args: string[], cwd = ROOT, input?: string) => run(['bunx', 'wrangler', ...args], cwd, input);

/** The Worker's dev wrangler.toml with production ids, vars and custom domains. */
function productionToml(w: WorkerCfg): string {
  const dir = join(ROOT, w.dir);
  const lines = readFileSync(join(dir, 'wrangler.toml'), 'utf8').split('\n');
  const out: string[] = [];
  let table = '';
  let database = '';
  for (const line of lines) {
    const t = line.trim();
    const header = /^\[\[?([^\]]+)\]\]?$/.exec(t);
    if (header) table = header[1];
    if (table === 'build') continue;
    if (t.startsWith('main =')) {
      out.push(`main = "${join(dir, 'build/worker/shim.mjs')}"`);
      continue;
    }
    if (t.startsWith('migrations_dir')) continue;
    if (t.startsWith('database_name')) database = /"(.+)"/.exec(t)?.[1] ?? '';
    if (t.startsWith('database_id')) {
      out.push(`database_id = "${d1Id(database)}"`);
      continue;
    }
    if (table === 'kv_namespaces' && t.startsWith('id =')) {
      const local = /"(.+)"/.exec(t)?.[1] ?? '';
      out.push(`id = "${cfg.kv[local] ?? local}"`);
      continue;
    }
    if (table === 'vars') {
      const m = /^([A-Z_]+)\s*=/.exec(t);
      if (m && m[1] in w.vars) continue;
    }
    out.push(line);
    if (t === '[vars]') for (const [k, v] of Object.entries(w.vars)) out.push(`${k} = ${JSON.stringify(v)}`);
    if (t.startsWith('workers_dev')) {
      if (w.domains.length > 0) {
        out.push(`routes = [${w.domains.map((d) => `{ pattern = "${d}", custom_domain = true }`).join(', ')}]`);
      }
    }
  }
  if (!lines.some((l) => l.trim() === '[vars]')) {
    out.push('[vars]', ...Object.entries(w.vars).map(([k, v]) => `${k} = ${JSON.stringify(v)}`));
  }
  return out.join('\n');
}

/** The production id of a D1 database. A database without one has not been created yet. */
function d1Id(name: string): string {
  const id = cfg.d1[name];
  if (!id || id.startsWith('<')) throw new Error(`D1 ${name} has no id in ${CONFIG_NAME}: create it with \`bunx wrangler d1 create ${name}\` and add the id`);
  return id;
}

/** D1 databases the Worker binds that have no production id yet. */
function missingDatabases(w: WorkerCfg): string[] {
  const toml = readFileSync(join(ROOT, w.dir, 'wrangler.toml'), 'utf8');
  return [...toml.matchAll(/^\s*database_name\s*=\s*"([^"]+)"/gm)].map((m) => m[1]).filter((db) => !cfg.d1[db] || cfg.d1[db].startsWith('<'));
}

/** Each database gets the migrations of the domains it holds (scripts/d1-databases.ts), in number order. */
function migrate(): void {
  const byDb = new Map<string, { n: number; name: string; path: string }[]>();
  const pkgs = join(ROOT, 'packages');
  for (const p of readdirSync(pkgs)) {
    const dir = join(pkgs, p, 'migrations');
    if (!existsSync(dir)) continue;
    for (const f of readdirSync(dir)) {
      const m = /^(\d+)_.*\.sql$/.exec(f);
      if (!m) continue;
      const db = databaseOf(p);
      byDb.set(db, [...(byDb.get(db) ?? []), { n: Number(m[1]), name: `${p}/${f}`, path: join(dir, f) }]);
    }
  }
  for (const [db, files] of byDb) {
    if (!cfg.d1[db] || cfg.d1[db].startsWith('<')) {
      log(`WARNING ${db}: no id in ${CONFIG_NAME}, migrations skipped (create it with \`bunx wrangler d1 create ${db}\`)`);
      continue;
    }
    files.sort((a, b) => a.n - b.n || a.name.localeCompare(b.name));
    const conf = join(OUT, `d1-${db}.toml`);
    writeFileSync(
      conf,
      `name = "fnchain-deploy-d1"\n[[d1_databases]]\nbinding = "DB"\ndatabase_name = "${db}"\ndatabase_id = "${d1Id(db)}"\n`,
    );
    const exec = (extra: string[]) => wrangler(['d1', 'execute', db, '--remote', '-c', conf, '--yes', ...extra]);
    exec(['--command', 'CREATE TABLE IF NOT EXISTS _deploy_migrations (name TEXT PRIMARY KEY, applied_at TEXT NOT NULL)']);
    const done = new Set<string>();
    const rows = JSON.parse(exec(['--json', '--command', 'SELECT name FROM _deploy_migrations']));
    for (const r of rows[0]?.results ?? []) done.add(r.name);
    for (const f of files) {
      if (done.has(f.name)) continue;
      exec(['--file', f.path]);
      exec(['--command', `INSERT INTO _deploy_migrations (name, applied_at) VALUES ('${f.name}', datetime('now'))`]);
      log(`${db}: applied ${f.name}`);
    }
    log(`${db}: migrations up to date (${files.length} files)`);
  }
}

function existingSecrets(name: string): Set<string> {
  try {
    const list = JSON.parse(wrangler(['secret', 'list', '--name', name, '--format', 'json']));
    return new Set(list.map((s: { name: string }) => s.name));
  } catch {
    return new Set();
  }
}

const PLATFORM_SECRETS = ['INTERNAL_SECRET', 'SESSION_SECRET', 'FEEDBACK_SECRET', 'FNCHAIN_ADMIN_TOKEN', 'KEY_PEPPER', 'SECURITY_INGEST_SECRET', 'CLIENT_IP_SECRET'];
const gen = () => randomBytes(32).toString('base64url');

/** Platform secrets that at least one deployed Worker already has. */
function deployedSecrets(): Set<string> {
  const out = new Set<string>();
  for (const w of cfg.workers) {
    const wanted = (w.secrets ?? []).filter((k) => PLATFORM_SECRETS.includes(k) && !out.has(k));
    if (wanted.length === 0) continue;
    const have = existingSecrets(w.name);
    for (const k of wanted) if (have.has(k)) out.add(k);
  }
  return out;
}

function loadSecrets(deployed: Set<string>): Record<string, string> {
  const s: Record<string, string> = existsSync(SECRETS_FILE) ? JSON.parse(readFileSync(SECRETS_FILE, 'utf8')) : {};
  for (const k of PLATFORM_SECRETS) if (!s[k] && !deployed.has(k)) s[k] = gen();
  writeFileSync(SECRETS_FILE, `${JSON.stringify(s, null, 2)}\n`, { mode: 0o600 });
  return s;
}

/** A new value for one platform secret, written to the file and set on every Worker that uses it. */
function rotate(name: string): void {
  if (!PLATFORM_SECRETS.includes(name) || name === 'KEY_PEPPER') throw new Error(`cannot rotate ${name}`);
  const s: Record<string, string> = existsSync(SECRETS_FILE) ? JSON.parse(readFileSync(SECRETS_FILE, 'utf8')) : {};
  s[name] = gen();
  writeFileSync(SECRETS_FILE, `${JSON.stringify(s, null, 2)}\n`, { mode: 0o600 });
  for (const w of cfg.workers.filter((x) => (x.secrets ?? []).includes(name))) {
    guard(w);
    wrangler(['secret', 'put', name, '--name', w.name], ROOT, s[name]);
    log(`${w.name}: rotated ${name}`);
  }
  if ((cfg.web.secrets ?? []).includes(name)) {
    wrangler(['secret', 'put', name, '--name', cfg.web.name], ROOT, s[name]);
    log(`${cfg.web.name}: rotated ${name}`);
  }
}

/** The web app's platform secrets that it does not have yet. */
function putWebSecrets(values: Record<string, string>): void {
  const web = cfg.web;
  const have = existingSecrets(web.name);
  for (const k of web.secrets ?? []) {
    if (/^DEV_/.test(k)) throw new Error(`${web.name}: ${k} is a dev-only setting and cannot be deployed`);
    if (have.has(k)) continue;
    const v = values[k];
    if (!v) throw new Error(`${k} is not in .deploy/secrets.json and ${web.name} does not have it; restore it from your password manager`);
    wrangler(['secret', 'put', k, '--name', web.name], ROOT, v);
    log(`${web.name}: set ${k}`);
  }
}

/** Dev mode must never reach production (M1): checked before anything is built or set. */
function guard(w: WorkerCfg): void {
  assertProduction(w.name, w.vars, [...(w.secrets ?? []), ...Object.keys(w.from_env ?? {})], productionToml(w));
}

function putSecrets(w: WorkerCfg, values: Record<string, string>): void {
  guard(w);
  const have = existingSecrets(w.name);
  for (const k of w.secrets ?? []) {
    if (have.has(k)) continue;
    const v = values[k];
    if (!v) throw new Error(`${k} is not in .deploy/secrets.json and ${w.name} does not have it; restore it from your password manager`);
    wrangler(['secret', 'put', k, '--name', w.name], ROOT, v);
    log(`${w.name}: set ${k}`);
  }
  for (const [k, envName] of Object.entries(w.from_env ?? {})) {
    const v = process.env[envName];
    if (v) {
      wrangler(['secret', 'put', k, '--name', w.name], ROOT, v);
      log(`${w.name}: set ${k} from ${envName}`);
    } else if (!have.has(k)) log(`${w.name}: ${k} missing (set ${envName} and redeploy)`);
  }
  for (const k of w.provided ?? []) if (!have.has(k)) log(`${w.name}: ${k} not set yet (optional; set it with wrangler secret put)`);
}

function deployWorker(w: WorkerCfg, values: Record<string, string>): void {
  const dir = join(ROOT, w.dir);
  guard(w);
  log(`building ${w.name}`);
  run(['worker-build', '--release'], dir);
  const conf = join(OUT, `${w.name}.toml`);
  writeFileSync(conf, productionToml(w));
  try {
    wrangler(['deploy', '-c', conf], dir);
  } catch (e) {
    // Code 10072: the account's cron trigger limit. The script and routes are live; only the cron is missing.
    if (!String(e).includes('code: 10072')) throw e;
    log(`WARNING ${w.name}: cron trigger not registered (account cron limit, code 10072); script and routes are live`);
  }
  log(`deployed ${w.name}${w.domains.length ? ` → ${w.domains.join(', ')}` : ''}`);
  putSecrets(w, values);
}

function deployWeb(values: Record<string, string>): void {
  const web = cfg.web;
  const dir = join(ROOT, web.dir);
  for (const k of Object.keys(web.vars)) if (/^DEV_/.test(k)) throw new Error(`${web.name}: ${k} is a dev-only setting and cannot be deployed`);
  log(`building ${web.name}`);
  run(['bun', 'run', 'sync:brand'], dir);
  // Public (NEXT_PUBLIC_*) vars go into the build as well, so a page rendered at build time sees them
  // (the analytics key, ADR-050); the Worker reads every var again at run time.
  const publicVars = Object.fromEntries(Object.entries(web.vars).filter(([k]) => k.startsWith('NEXT_PUBLIC_')));
  run(['bunx', 'opennextjs-cloudflare', 'build'], dir, undefined, publicVars);
  // The prerendered pages go into the Worker's static assets, where the static assets incremental cache reads them
  // (open-next.config.ts, MEM-059). `opennextjs-cloudflare deploy` does this itself; this script runs `wrangler deploy`.
  run(['bun', 'scripts/populate-cache.ts'], dir);
  const base = JSON.parse(
    readFileSync(join(dir, 'wrangler.jsonc'), 'utf8').replace(/^\s*\/\/.*$/gm, ''),
  ) as Record<string, unknown>;
  const kv = (base.kv_namespaces ?? []) as { binding: string; id: string }[];
  const conf = {
    ...base,
    $schema: undefined,
    kv_namespaces: kv.map((k) => ({ ...k, id: cfg.kv[k.id] ?? k.id })),
    main: join(dir, '.open-next/worker.js'),
    assets: { directory: join(dir, '.open-next/assets'), binding: 'ASSETS' },
    vars: web.vars,
    workers_dev: false,
    routes: web.domains.map((d) => ({ pattern: d, custom_domain: true })),
  };
  const file = join(OUT, `${web.name}.json`);
  writeFileSync(file, JSON.stringify(conf, null, 2));
  wrangler(['deploy', '-c', file], dir);
  log(`deployed ${web.name} → ${web.domains.join(', ')}`);
  putWebSecrets(values);
}

/** Each bucket in r2_expire_days gets one rule that deletes objects after that many days. */
function storage(): void {
  for (const [bucket, days] of Object.entries(cfg.r2_expire_days ?? {})) {
    const name = `expire-after-${days}d`;
    if (wrangler(['r2', 'bucket', 'lifecycle', 'list', bucket]).includes(`Expire objects after ${days} days`)) continue;
    wrangler(['r2', 'bucket', 'lifecycle', 'add', bucket, name, '', '--expire-days', String(days), '-y']);
    log(`${bucket}: objects expire after ${days} days`);
  }
  for (const [bucket, prefixes] of Object.entries(cfg.r2_expire_prefix ?? {})) {
    const rules = wrangler(['r2', 'bucket', 'lifecycle', 'list', bucket]);
    for (const [prefix, days] of Object.entries(prefixes)) {
      const name = `expire-${prefix.replace(/[^a-z0-9]+/gi, '')}-after-${days}d`;
      if (rules.includes(name)) continue;
      wrangler(['r2', 'bucket', 'lifecycle', 'add', bucket, name, prefix, '--expire-days', String(days), '-y']);
      log(`${bucket}: ${prefix} expires after ${days} days`);
    }
  }
}

function main(): void {
  for (const k of ['CLOUDFLARE_API_TOKEN', 'CLOUDFLARE_ACCOUNT_ID']) {
    if (!process.env[k]) throw new Error(`${k} is not set`);
  }
  assertReady(cfg);
  mkdirSync(OUT, { recursive: true });
  const args = withoutConfigFlag(process.argv.slice(2));
  if (args[0] === 'migrate') return migrate();
  if (args[0] === 'storage') return storage();
  if (args[0] === 'rotate') return rotate(args[1] ?? '');
  const values = loadSecrets(deployedSecrets());
  if (args[0] === 'secrets') {
    for (const w of cfg.workers) putSecrets(w, values);
    putWebSecrets(values);
    return;
  }
  const only = new Set(args);
  if (only.size === 0) {
    migrate();
    storage();
  }
  for (const w of cfg.workers) {
    if (only.size > 0 && !only.has(w.name)) continue;
    const missing = missingDatabases(w);
    if (missing.length > 0) {
      log(`WARNING ${w.name} skipped: D1 ${missing.join(', ')} has no id in ${CONFIG_NAME} yet`);
      continue;
    }
    deployWorker(w, values);
  }
  if (only.size === 0 || only.has(cfg.web.name)) deployWeb(values);
  log('done');
}

main();
