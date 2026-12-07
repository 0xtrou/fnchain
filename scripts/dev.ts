// Local dev stack: every Worker in the contract table, the shared local D1, and the web app.
//
//   bun run dev:stack             start everything in the foreground (Ctrl-C stops it)
//   bun run dev:stack --detach    start, wait until ready, then leave it running
//   bun run dev:stop              stop a detached stack
//   bun scripts/dev.ts --no-web   skip the Next.js app
//   bun scripts/dev.ts --only gateway,identity   start a subset (names or packages)
//   bun scripts/dev.ts --polar-sandbox  billing pays through the Polar sandbox instead of the dev
//                                 provider: ids from deploy/sandbox.json, token from
//                                 SNAPFZZ_POLAR_SANDBOX_API_KEY, webhook secret from
//                                 SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET (payment e2e test)
//
// The Worker list comes from governance/product/design/internal-contracts.md §1.
// A Worker whose package is not in this checkout is skipped with a message.
// State (secrets, persisted D1/KV/DO data, logs, pids) lives in .dev-state/ (gitignored).
import { spawn, spawnSync } from 'node:child_process';
import { randomBytes } from 'node:crypto';
import { closeSync, existsSync, mkdirSync, openSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { CORE_DB, databaseOf } from './d1-databases';

const ROOT = resolve(import.meta.dir, '..');
const STATE = join(ROOT, '.dev-state');
const PERSIST = join(STATE, 'persist');
const LOGS = join(STATE, 'logs');
const PIDS = join(STATE, 'pids.json');
const SECRETS = join(STATE, 'secrets.json');
const CONTRACT = join(ROOT, 'governance/product/design/internal-contracts.md');
const READY_TIMEOUT_MS = 6 * 60_000;
const WEB_PORT = 3000;

export type Worker = { name: string; dir: string; port: number | null; web: boolean };

/** Parse the Workers table of the contract: `| name | package | port | owns |`. */
export function parseContract(markdown: string): Worker[] {
  const out: Worker[] = [];
  const section = markdown.split(/^## 1\./m)[1]?.split(/^## 2\./m)[0] ?? '';
  for (const line of section.split('\n')) {
    const cells = line.split('|').map((c) => c.trim());
    if (cells.length < 5 || !/packages\//.test(cells[2] ?? '')) continue;
    const name = (cells[1] ?? '').replace(/`/g, '');
    const dir = (cells[2] ?? '').replace(/`/g, '');
    const port = /^\d+$/.test(cells[3] ?? '') ? Number(cells[3]) : null;
    out.push({ name, dir, port, web: name === 'web' });
  }
  return out;
}

const log = (msg: string) => console.log(`[dev] ${msg}`);
const hasConfig = (dir: string) => existsSync(join(ROOT, dir, 'wrangler.toml'));

/** One generated set of dev secrets, kept between runs so sessions and keys survive a restart. */
function loadSecrets(): Record<string, string> {
  if (existsSync(SECRETS)) {
    const kept: Record<string, string> = JSON.parse(readFileSync(SECRETS, 'utf8'));
    // Secrets added after the state was first written (the jackpot's CLIENT_IP_SECRET, ADR-046).
    if (!kept.CLIENT_IP_SECRET) {
      kept.CLIENT_IP_SECRET = randomBytes(32).toString('hex');
      writeFileSync(SECRETS, `${JSON.stringify(kept, null, 2)}\n`, { mode: 0o600 });
    }
    return kept;
  }
  const hex = () => randomBytes(32).toString('hex');
  const s = {
    INTERNAL_SECRET: hex(),
    SESSION_SECRET: hex(),
    KEY_PEPPER: hex(),
    FEEDBACK_SECRET: hex(),
    POLAR_WEBHOOK_SECRET: hex(),
    SNAPFZZ_ADMIN_TOKEN: hex(),
    SECURITY_INGEST_SECRET: hex(),
    CLIENT_IP_SECRET: hex(),
    POLAR_ACCESS_TOKEN: 'dev-not-used',
    DEV_PAYMENTS: '1',
  };
  mkdirSync(STATE, { recursive: true });
  writeFileSync(SECRETS, `${JSON.stringify(s, null, 2)}\n`, { mode: 0o600 });
  return s;
}

/** `.dev.vars` for one Worker: the shared secrets, RPC node URLs from the environment, and any
 *  key its own `.dev.vars.example` adds (with the example's value). */
/** Billing vars that point the local stack at the Polar sandbox (`--polar-sandbox`). */
function polarSandboxVars(): Record<string, string> {
  const token = process.env.SNAPFZZ_POLAR_SANDBOX_API_KEY;
  const secret = process.env.SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET;
  if (!token || !secret) throw new Error('--polar-sandbox needs SNAPFZZ_POLAR_SANDBOX_API_KEY and SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET');
  const ids: Record<string, string> = JSON.parse(readFileSync(join(ROOT, 'deploy/sandbox.json'), 'utf8'));
  const vars: Record<string, string> = { POLAR_ACCESS_TOKEN: token, POLAR_WEBHOOK_SECRET: secret, DEV_PAYMENTS: '0' };
  for (const [k, v] of Object.entries(ids)) if (/^POLAR_[A-Z0-9_]+$/.test(k)) vars[k] = v;
  return vars;
}

function writeDevVars(dir: string, secrets: Record<string, string>, extra: Record<string, string> = {}): void {
  // Dev mode is explicit and lives only in .dev.vars, which is never deployed.
  // Turnstile: Cloudflare's always-pass test secret. Its replies carry hostname example.com and no
  // action, so the hostname list adds example.com and the action check is off (empty).
  const turnstile = {
    TURNSTILE_SECRET_KEY: '1x0000000000000000000000000000000AA',
    TURNSTILE_HOSTNAMES: 'localhost,127.0.0.1,example.com',
    TURNSTILE_ACTION: '',
  };
  // The EVM Worker's toolchain origin in wrangler.toml is production's (containers.snapfzz.com): a dev
  // stack must never call it. Point it at loopback (a local toolchain container, or nothing: 503).
  const toolchain = dir.includes('packages/evm/workers/chain') ? { EVM_CONTAINERS_ORIGIN: process.env.EVM_CONTAINERS_ORIGIN ?? 'http://127.0.0.1:8081' } : {};
  const vars: Record<string, string> = { ...turnstile, ...secrets, ...toolchain, ...extra, ENVIRONMENT: 'dev', DEV_MODE: '1' };
  const example = join(ROOT, dir, '.dev.vars.example');
  if (existsSync(example)) {
    for (const line of readFileSync(example, 'utf8').split('\n')) {
      const m = /^([A-Z][A-Z0-9_]*)=(.*)$/.exec(line.trim());
      if (m && !(m[1] in vars)) vars[m[1]] = m[2];
    }
  }
  for (const [k, v] of Object.entries(process.env)) {
    // RPC node URLs, and the engine host origin (ADR-045) to forward the heavy APIs to it.
    if (v && /^(RPC_[A-Z0-9_]+|ENGINE_HOST_ORIGIN)$/.test(k)) vars[k] = v;
  }
  const body = Object.entries(vars).map(([k, v]) => `${k}=${v}`).join('\n');
  writeFileSync(join(ROOT, dir, '.dev.vars'), `# generated by scripts/dev.ts, do not edit or commit\n${body}\n`, { mode: 0o600 });
}

function wrangler(args: string[], cwd: string): { ok: boolean; out: string; stdout: string } {
  const r = spawnSync('bunx', ['wrangler', ...args], { cwd, encoding: 'utf8', env: { ...process.env, WRANGLER_SEND_METRICS: 'false' } });
  return { ok: r.status === 0, out: `${r.stdout}${r.stderr}`, stdout: r.stdout };
}

/** Every domain's migrations, in number order, into its local D1 (`snapfzz-core`, or the
 *  database scripts/d1-databases.ts names). `configDir` is a Worker that binds that database. */
function migrate(db: string, configDir: string): void {
  const files: { n: number; name: string; path: string }[] = [];
  const pkgs = join(ROOT, 'packages');
  for (const p of readdirSync(pkgs)) {
    const dir = join(pkgs, p, 'migrations');
    if (!existsSync(dir) || databaseOf(p) !== db) continue;
    for (const f of readdirSync(dir)) {
      const m = /^(\d+)_.*\.sql$/.exec(f);
      if (m) files.push({ n: Number(m[1]), name: `${p}/${f}`, path: join(dir, f) });
    }
  }
  files.sort((a, b) => a.n - b.n || a.name.localeCompare(b.name));
  const exec = (extra: string[]) => wrangler(['d1', 'execute', db, '--local', '--persist-to', PERSIST, ...extra], join(ROOT, configDir));
  exec(['--command', 'CREATE TABLE IF NOT EXISTS _dev_migrations (name TEXT PRIMARY KEY)']);
  const done = new Set<string>();
  const rows = exec(['--json', '--command', 'SELECT name FROM _dev_migrations']);
  if (rows.ok) {
    try {
      for (const r of JSON.parse(rows.stdout)[0]?.results ?? []) done.add(r.name);
    } catch {
      // an unreadable ledger means everything is applied again, which the migrations tolerate
    }
  }
  for (const f of files) {
    if (done.has(f.name)) continue;
    const r = exec(['--file', f.path]);
    if (!r.ok) throw new Error(`migration ${f.name} failed:\n${r.out}`);
    exec(['--command', `INSERT INTO _dev_migrations (name) VALUES ('${f.name}')`]);
    log(`${db}: applied ${f.name}`);
  }
  if (files.length === 0) log(`${db}: no migrations found`);
}

const ROUTER_PORT = Number(process.env.SNAPFZZ_DEV_ROUTER_PORT ?? 8780);
const CONFIGS = join(STATE, 'configs');
/** `snapfzz-identity-auth` -> `identity`: the key the proxy and router use for a Worker. */
const targetOf = (w: Worker) => w.name.split('-')[1] ?? w.name;

/** A dev copy of a Worker's wrangler.toml for the shared session: absolute `main`, no `[build]`
 *  (wrangler runs every [build] in the primary's directory, so the Workers are built here). */
function sessionConfig(w: Worker, indexerRuns: boolean): string {
  const dir = join(ROOT, w.dir);
  let text = readFileSync(join(dir, 'wrangler.toml'), 'utf8');
  text = text.replace(/^main\s*=\s*"([^"]+)"/m, (_m, main: string) => `main = "${resolve(dir, main)}"`);
  text = text.replace(/^\[build\][\s\S]*?(?=^\[|(?![\s\S]))/m, '');
  // A queue has one consumer: when the real indexer runs, the billing stub stops collecting events.
  if (indexerRuns && w.dir.includes('billing-stub')) text = text.replace(/^\[\[queues\.consumers\]\][\s\S]*?(?=^\[|(?![\s\S]))/m, '');
  const out = join(CONFIGS, w.name);
  mkdirSync(out, { recursive: true });
  writeFileSync(join(out, 'wrangler.toml'), text);
  writeFileSync(join(out, '.dev.vars'), readFileSync(join(dir, '.dev.vars'), 'utf8'), { mode: 0o600 });
  return join(out, 'wrangler.toml');
}

function routerConfig(workers: Worker[]): string {
  const out = join(CONFIGS, 'router');
  mkdirSync(out, { recursive: true });
  const services = workers
    .filter((w) => w.port !== null)
    .map((w) => `[[services]]\nbinding = "T_${targetOf(w).toUpperCase()}"\nservice = "${w.name}"\n`)
    .join('\n');
  const text = `name = "snapfzz-dev-router"\nmain = "${join(ROOT, 'scripts/dev-router/index.ts')}"\ncompatibility_date = "2026-12-01"\nworkers_dev = false\n\n${services}`;
  writeFileSync(join(out, 'wrangler.toml'), text);
  return join(out, 'wrangler.toml');
}

/** Build every Rust Worker in its own directory, a few at a time. */
async function buildAll(workers: Worker[]): Promise<void> {
  const queue = workers.filter((w) => /^\[build\]/m.test(readFileSync(join(ROOT, w.dir, 'wrangler.toml'), 'utf8')));
  const run = async () => {
    for (let w = queue.shift(); w; w = queue.shift()) {
      log(`building ${w.name}`);
      const code = await new Promise<number>((done) => {
        const c = spawn('worker-build', ['--release'], { cwd: join(ROOT, w.dir), stdio: 'ignore' });
        c.on('exit', (n) => done(n ?? 1));
      });
      if (code !== 0) throw new Error(`worker-build failed for ${w.name} (run it in ${w.dir} to see why)`);
    }
  };
  await Promise.all([run(), run(), run()]);
}

function startSession(workers: Worker[]): { name: string; pid: number; logFile: string } {
  const logFile = join(LOGS, 'wrangler.log');
  const fd = openSync(logFile, 'w');
  const configs = [routerConfig(workers), ...workers.map((w) => sessionConfig(w, workers.some((x) => x.name === 'snapfzz-usage-indexer')))];
  const args = ['wrangler', 'dev', ...configs.flatMap((c) => ['-c', c]), '--port', String(ROUTER_PORT), '--ip', '127.0.0.1',
    '--persist-to', PERSIST, '--inspector-port', '9330'];
  const child = spawn('bunx', args, {
    cwd: STATE,
    detached: true,
    stdio: ['ignore', fd, fd],
    env: { ...process.env, WRANGLER_SEND_METRICS: 'false', CI: '1' },
  });
  child.unref();
  closeSync(fd);
  return { name: 'wrangler-session', pid: child.pid ?? 0, logFile };
}

/** One listener per contract port, forwarding to the router with the target Worker named. */
function startProxy(workers: Worker[]): { name: string; pid: number; logFile: string } {
  const logFile = join(LOGS, 'proxy.log');
  const fd = openSync(logFile, 'w');
  const map = workers.filter((w) => w.port !== null).map((w) => `${w.port}=${targetOf(w)}`).join(',');
  const child = spawn('bun', [join(ROOT, 'scripts/dev.ts'), 'proxy', map], { cwd: ROOT, detached: true, stdio: ['ignore', fd, fd] });
  child.unref();
  closeSync(fd);
  return { name: 'proxy', pid: child.pid ?? 0, logFile };
}

function runProxy(map: string): void {
  for (const entry of map.split(',').filter(Boolean)) {
    const [port, target] = entry.split('=');
    Bun.serve({
      port: Number(port),
      hostname: '127.0.0.1',
      idleTimeout: 120,
      fetch(req) {
        const u = new URL(req.url);
        const headers = new Headers(req.headers);
        headers.set('x-snapfzz-dev-target', target);
        headers.delete('accept-encoding');
        return fetch(`http://127.0.0.1:${ROUTER_PORT}${u.pathname}${u.search}`, {
          method: req.method,
          headers,
          body: req.body,
          redirect: 'manual',
        }).then((r) => {
          const h = new Headers(r.headers);
          h.delete('content-encoding');
          h.delete('content-length');
          return new Response(r.body, { status: r.status, statusText: r.statusText, headers: h });
        }).catch((e) => Response.json({ error: { code: 'upstream_unavailable', message: String(e) } }, { status: 502 }));
      },
    });
  }
  console.log(`[proxy] ${map}`);
}

function startWeb(): { name: string; pid: number; logFile: string } {
  const logFile = join(LOGS, 'web.log');
  const fd = openSync(logFile, 'w');
  const origin = (port: number) => `http://127.0.0.1:${port}`;
  const child = spawn('bun', ['run', '--filter', '@snapfzz-api/web', 'dev'], {
    cwd: ROOT,
    detached: true,
    stdio: ['ignore', fd, fd],
    env: {
      ...process.env,
      PORT: String(WEB_PORT),
      SNAPFZZ_MOCK: '0',
      SNAPFZZ_AUTH_ORIGIN: origin(8788),
      SNAPFZZ_BILLING_ORIGIN: origin(8789),
      SNAPFZZ_READ_ORIGIN: origin(8790),
      SNAPFZZ_API_ORIGIN: origin(8787),
      SNAPFZZ_STATUS_ORIGIN: origin(8794),
      SNAPFZZ_WEB_ORIGIN: `http://127.0.0.1:${WEB_PORT}`,
      // Signs the visitor address the web app forwards to billing (ADR-046).
      CLIENT_IP_SECRET: loadSecrets().CLIENT_IP_SECRET ?? '',
    },
  });
  child.unref();
  closeSync(fd);
  return { name: 'web', pid: child.pid ?? 0, logFile };
}

async function answers(port: number): Promise<boolean> {
  try {
    const r = await fetch(`http://127.0.0.1:${port}/`, { signal: AbortSignal.timeout(1500) });
    return r.status < 500;
  } catch {
    return false;
  }
}

const alive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

function killAll(pids: number[]): void {
  for (const pid of pids) {
    for (const target of [-pid, pid]) {
      try {
        process.kill(target, 'SIGTERM');
      } catch {
        // already gone
      }
    }
  }
}

function stop(): void {
  if (!existsSync(PIDS)) return log('nothing to stop');
  const pids: number[] = JSON.parse(readFileSync(PIDS, 'utf8')).map((p: { pid: number }) => p.pid);
  killAll(pids);
  spawnSync('pkill', ['-f', 'workerd serve']);
  rmSync(PIDS, { force: true });
  log(`stopped ${pids.length} processes`);
}

async function start(): Promise<void> {
  const argv = process.argv.slice(2);
  const detach = argv.includes('--detach');
  const withWeb = !argv.includes('--no-web');
  const only = (argv[argv.indexOf('--only') + 1] ?? '').split(',').filter((s) => argv.includes('--only') && s);
  const contract = parseContract(readFileSync(CONTRACT, 'utf8'));
  if (contract.length === 0) throw new Error('no Workers found in the contract table');

  const pick = (w: Worker) => only.length === 0 || only.some((o) => w.name.includes(o) || w.dir.includes(o));
  const present: Worker[] = [];
  for (const w of contract.filter((x) => !x.web)) {
    if (!hasConfig(w.dir)) log(`skip ${w.name}: ${w.dir} has no wrangler.toml in this checkout`);
    else if (pick(w)) present.push(w);
  }
  if (present.length === 0) throw new Error('no Worker to start');
  // The gateway's AccountDO binding needs a script named snapfzz-billing-account (ADR-028). When
  // the account Worker is not started, the gateway's own dev stub stands in for it.
  const stub = 'packages/gateway/workers/gateway/dev/billing-stub';
  if (!present.some((w) => w.name === 'snapfzz-billing-account') && present.some((w) => w.name === 'snapfzz-gateway-gateway') && hasConfig(stub)) {
    log(`snapfzz-billing-account is missing: using the gateway dev stub (${stub}); billing steps of the e2e test will skip`);
    present.push({ name: 'snapfzz-billing-account', dir: stub, port: null, web: false });
  }

  if (existsSync(PIDS)) {
    log('a stack is already recorded; stopping it first');
    stop();
  }
  mkdirSync(PERSIST, { recursive: true });
  mkdirSync(LOGS, { recursive: true });

  const secrets = loadSecrets();
  const sandbox = argv.includes('--polar-sandbox') ? polarSandboxVars() : {};
  for (const w of present) writeDevVars(w.dir, secrets, w.name === 'snapfzz-billing-billing' ? sandbox : {});
  if (argv.includes('--polar-sandbox')) log('billing pays through the Polar sandbox (deploy/sandbox.json)');
  log(`wrote .dev.vars for ${present.length} Workers from one set of dev secrets (.dev-state/secrets.json)`);

  const dbs = new Set([CORE_DB, ...readdirSync(join(ROOT, 'packages')).map(databaseOf)]);
  for (const db of dbs) {
    const host = present.find((w) => readFileSync(join(ROOT, w.dir, 'wrangler.toml'), 'utf8').includes(`database_name = "${db}"`));
    if (host) migrate(db, host.dir);
    else log(`no Worker binds ${db}; its migrations are not applied`);
  }

  const ports = [ROUTER_PORT, ...present.flatMap((w) => (w.port === null ? [] : [w.port])), ...(withWeb ? [WEB_PORT] : [])];
  for (const port of ports) {
    if (await answers(port)) throw new Error(`port ${port} is already in use by another process; stop it (or run \`bun run dev:stop\`) and try again`);
  }
  await buildAll(present);
  const session = startSession(present);
  const proxy = startProxy(present);
  const started = [session, proxy];
  const waiting = [{ port: ROUTER_PORT, ...session }, ...present.filter((w) => w.port !== null).map((w) => ({ port: w.port as number, ...proxy, name: w.name }))];
  if (withWeb) {
    if (existsSync(join(ROOT, 'node_modules'))) {
      const web = startWeb();
      started.push(web);
      waiting.push({ port: WEB_PORT, ...web });
    } else {
      log('skip web: run `bun install` first');
    }
  }
  writeFileSync(PIDS, JSON.stringify(started.map(({ name, pid }) => ({ name, pid }))));

  const stopAndExit = () => {
    stop();
    process.exit(0);
  };
  if (!detach) {
    process.on('SIGINT', stopAndExit);
    process.on('SIGTERM', stopAndExit);
  }

  log(`waiting for ${waiting.length} processes (first builds take a few minutes; logs in .dev-state/logs/)`);
  const deadline = Date.now() + READY_TIMEOUT_MS;
  const pending = new Set(waiting.map((w) => w.name));
  while (pending.size > 0) {
    for (const w of waiting.filter((x) => pending.has(x.name))) {
      if (await answers(w.port)) {
        pending.delete(w.name);
        log(`ready  ${w.name.padEnd(28)} http://127.0.0.1:${w.port}`);
      } else if (!alive(w.pid)) {
        const tail = readFileSync(w.logFile, 'utf8').split('\n').slice(-15).join('\n');
        stop();
        throw new Error(`${w.name} exited before it was ready (${w.logFile}):\n${tail}`);
      }
    }
    if (Date.now() > deadline) {
      stop();
      throw new Error(`not ready after ${READY_TIMEOUT_MS / 1000}s: ${[...pending].join(', ')}`);
    }
    if (pending.size > 0) await new Promise((r) => setTimeout(r, 1500));
  }
  log('stack is up');
  if (detach) return;
  log('Ctrl-C to stop');
  await new Promise(() => {});
}

if (import.meta.main) {
  const cmd = process.argv[2];
  if (cmd === 'stop') stop();
  else if (cmd === 'proxy') runProxy(process.argv[3] ?? '');
  else
    start().catch((e) => {
      console.error(`[dev] ${e instanceof Error ? e.message : e}`);
      process.exit(1);
    });
}
