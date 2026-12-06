// Public RPC provider test (DEC-064, ADR-042): tests every endpoint of the directory for the capabilities
// the catalog APIs need, writes the flags back and prints which API works where.
//   bun run rpc:test                    probe every endpoint, write `supports` into packages/catalog/rpc/*.json
//   bun run rpc:test --dry              probe and print, write nothing
//   bun run rpc:test --only evm:1       probe only networks whose name contains the text
//   bun run rpc:test --check            no network: validate the committed flags (exit 1 when an API has no working
//                                       endpoint on its main network, or the maps disagree with apis.json and the code)
//   bun run rpc:test --check --live     probe first (writes nothing), then check
// One source of truth: packages/catalog/rpc/methods.json (probes and method -> capability) and needs.json
// (methods per API). The resolver in packages/shared/edge/src/rpc.rs embeds the same files.
import { existsSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pretty } from './rpc-json';

const ROOT = join(import.meta.dir, '..');
const RPC_DIR = join(ROOT, 'packages/catalog/rpc');
const TIMEOUT_MS = 8000;
const ENDPOINT_CONCURRENCY = 24;
const HOST_CONCURRENCY: Record<string, number> = { 'toncenter.com': 1, 'testnet.toncenter.com': 1 };
const DEFAULT_HOST_CONCURRENCY = 3;
const ATTEMPTS = 3;

const args = process.argv.slice(2);
const DRY = args.includes('--dry');
const CHECK = args.includes('--check');
const LIVE = args.includes('--live');
const ONLY = args.includes('--only') ? args[args.indexOf('--only') + 1] : undefined;

type Json = null | boolean | number | string | Json[] | { [k: string]: Json };
type Probe = { method?: string; params?: Json; graphql?: string; get?: string; expect: string; path?: string };
type KindSpec = {
  methods: Record<string, string>;
  probes: Record<string, Probe[]>;
  ranges?: Record<string, { method: string; ladder: number[] }>;
  batch?: boolean;
};
type Methods = { main: Record<string, string>; samples: Record<string, string>; kinds: Record<string, KindSpec> };
type Supports = Record<string, boolean | number>;
type Endpoint = { url: string; supports?: Supports; [k: string]: unknown };
type Group = { network: string; name: string; kind: string; endpoints: Endpoint[] };
type FileState = { path: string; raw: { [k: string]: unknown; networks: unknown }; groups: Group[]; before: string };
type NeedEntry = { [kind: string]: unknown; networks?: string[]; main?: string };

const readJson = <T>(p: string): T => JSON.parse(readFileSync(p, 'utf8')) as T;
const methods = readJson<Methods>(join(RPC_DIR, 'methods.json'));
const needs = readJson<{ apis: Record<string, NeedEntry> }>(join(RPC_DIR, 'needs.json')).apis;

// ---------------------------------------------------------------- directory files

function loadFiles(): FileState[] {
  const out: FileState[] = [];
  for (const chain of ['evm', 'solana', 'sui', 'ton', 'bitcoin']) {
    const path = join(RPC_DIR, `${chain}.json`);
    const text = readFileSync(path, 'utf8');
    const raw = JSON.parse(text) as FileState['raw'];
    const groups: Group[] = [];
    if (chain === 'evm') {
      // evm.json is keyed by chain id and every group is an `evm` kind.
      const nets = raw.networks as Record<string, { network: string; name: string; endpoints: Endpoint[] }>;
      for (const n of Object.values(nets)) groups.push({ network: n.network, name: n.name, kind: 'evm', endpoints: n.endpoints });
    } else {
      groups.push(...(raw.networks as Group[]));
    }
    out.push({ path, raw, groups, before: text });
  }
  return out;
}

// ---------------------------------------------------------------- probing

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const gates = new Map<string, { n: number; waiters: (() => void)[]; max: number }>();
async function withHost<T>(url: string, fn: () => Promise<T>): Promise<T> {
  const host = new URL(url).host;
  let g = gates.get(host);
  if (!g) gates.set(host, (g = { n: 0, waiters: [], max: HOST_CONCURRENCY[host] ?? DEFAULT_HOST_CONCURRENCY }));
  while (g.n >= g.max) await new Promise<void>((r) => g.waiters.push(r));
  g.n++;
  try {
    return await fn();
  } finally {
    g.n--;
    g.waiters.shift()?.();
  }
}

type Reply = { ok: boolean; status?: number; body?: unknown; text?: string };

async function http(url: string, init: RequestInit): Promise<Reply> {
  for (let attempt = 1; attempt <= ATTEMPTS; attempt++) {
    let retry = 0;
    try {
      const r = await withHost(url, () => fetch(url, { ...init, signal: AbortSignal.timeout(TIMEOUT_MS) }));
      const text = await r.text();
      if (r.status === 429) retry = 1200 * attempt;
      else if (r.status >= 500) retry = 500 * attempt;
      else {
        let body: unknown;
        try {
          body = JSON.parse(text);
        } catch {
          body = undefined;
        }
        return { ok: r.ok, status: r.status, body, text };
      }
    } catch {
      retry = 500 * attempt;
    }
    if (attempt < ATTEMPTS) await sleep(retry);
  }
  return { ok: false };
}

const postJson = (url: string, body: unknown) =>
  http(url, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });

const at = (v: unknown, path: string): unknown =>
  path.split('.').reduce<unknown>((o, k) => (o !== null && typeof o === 'object' ? (o as Record<string, unknown>)[k] : undefined), v);

function meets(expect: string, v: unknown): boolean {
  switch (expect) {
    case 'hex':
      return typeof v === 'string' && /^0x[0-9a-fA-F]*$/.test(v);
    case 'number':
      return typeof v === 'number' || (typeof v === 'string' && v.trim() !== '' && Number.isFinite(Number(v)));
    case 'string':
      return typeof v === 'string' && v.length > 0;
    case 'object':
      return v !== null && typeof v === 'object' && !Array.isArray(v);
    case 'array':
      return Array.isArray(v);
    case 'nonempty':
      return Array.isArray(v) && v.length > 0;
    case 'nullable':
      return v !== undefined;
    default:
      return v !== undefined && v !== null;
  }
}

type Target = { url: string; kind: string; network: string; chainId?: number };

async function runProbe(t: Target, p: Probe): Promise<{ ok: boolean; result?: unknown }> {
  let result: unknown;
  if (p.get !== undefined) {
    const address = methods.samples[t.network] ?? '';
    const r = await http(t.url.replace(/\/$/, '') + p.get.replace('{address}', address), { method: 'GET' });
    if (!r.ok) return { ok: false };
    result = r.body !== undefined ? r.body : r.text?.trim();
  } else if (p.graphql !== undefined) {
    const r = await postJson(t.url, { query: p.graphql });
    const b = r.body as { data?: unknown; errors?: unknown } | undefined;
    if (!r.ok || !b || b.errors || b.data == null) return { ok: false };
    result = b.data;
  } else {
    const r = await postJson(t.url, { jsonrpc: '2.0', id: 1, method: p.method, params: p.params ?? [] });
    const b = r.body as { result?: unknown; error?: unknown } | undefined;
    if (!r.ok || !b || b.error != null || !('result' in b)) return { ok: false };
    result = b.result;
  }
  if (!meets(p.expect, result)) return { ok: false, result };
  if (p.path && at(result, p.path) == null) return { ok: false, result };
  if (t.kind === 'evm' && p.method === 'eth_chainId' && Number.parseInt(String(result), 16) !== t.chainId) return { ok: false, result };
  return { ok: true, result };
}

const hex = (n: number) => `0x${n.toString(16)}`;
const TRANSFER = '0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef';

// A public endpoint that answers "no" may only be rate limiting us, so every "no" is asked once more after a pause.
const SECOND_CHANCE_MS = 2000;
async function twice<T>(good: (v: T) => boolean, run: () => Promise<T>): Promise<T> {
  const first = await run();
  if (good(first)) return first;
  await sleep(SECOND_CHANCE_MS);
  return run();
}

async function testEndpoint(g: Group, e: Endpoint): Promise<Supports> {
  const spec = methods.kinds[g.kind]!;
  const t: Target = { url: e.url, kind: g.kind, network: g.network, chainId: g.kind === 'evm' ? Number(g.network.split(':')[1]) : undefined };
  const caps: Supports = {};
  const names = [...Object.keys(spec.probes), ...Object.keys(spec.ranges ?? {}), ...(spec.batch ? ['batch'] : [])];
  let head = 0;
  for (const [cap, probes] of Object.entries(spec.probes)) {
    const all = async () => {
      for (const p of probes) {
        const r = await runProbe(t, p);
        if (!r.ok) return false;
        if (p.method === 'eth_blockNumber') head = Number.parseInt(String(r.result), 16);
      }
      return true;
    };
    caps[cap] = await twice((ok) => ok, all);
    if (cap === 'read' && !caps[cap]) {
      // Dead or on the wrong chain: nothing else is worth asking.
      return order(caps, names);
    }
  }
  for (const [cap, r] of Object.entries(spec.ranges ?? {})) {
    let max = 0;
    for (const range of r.ladder) {
      if (head < range) break;
      const ask = async () => {
        const res = await postJson(t.url, {
          jsonrpc: '2.0', id: 1, method: r.method,
          params: [{ fromBlock: hex(head - range + 1), toBlock: hex(head), topics: [TRANSFER] }],
        });
        return res.ok && Array.isArray((res.body as { result?: unknown } | undefined)?.result);
      };
      if (!(await twice((ok) => ok, ask))) break;
      max = range;
    }
    caps[cap] = max;
  }
  if (spec.batch) {
    const ask = async () => {
      const res = await postJson(t.url, [
        { jsonrpc: '2.0', id: 1, method: 'eth_chainId', params: [] },
        { jsonrpc: '2.0', id: 2, method: 'eth_blockNumber', params: [] },
      ]);
      return res.ok && Array.isArray(res.body) && res.body.length === 2;
    };
    caps.batch = await twice((ok) => ok, ask);
  }
  return order(caps, names);
}

const order = (caps: Supports, names: string[]): Supports =>
  Object.fromEntries(names.map((n) => [n, caps[n] ?? (n === 'logsRange' ? 0 : false)]));

async function pool<T>(items: T[], n: number, fn: (t: T) => Promise<void>): Promise<void> {
  let i = 0;
  await Promise.all(Array.from({ length: Math.min(n, items.length) }, async () => {
    while (i < items.length) await fn(items[i++]!);
  }));
}

async function probeAll(files: FileState[]): Promise<void> {
  const jobs: { g: Group; e: Endpoint }[] = [];
  for (const f of files)
    for (const g of f.groups)
      if (!ONLY || g.network.includes(ONLY)) for (const e of g.endpoints) jobs.push({ g, e });
  let done = 0;
  await pool(jobs, ENDPOINT_CONCURRENCY, async ({ g, e }) => {
    e.supports = await testEndpoint(g, e);
    if (++done % 20 === 0 || done === jobs.length) console.log(`probed ${done}/${jobs.length} endpoints`);
  });
}

function writeFiles(files: FileState[]): void {
  const now = new Date().toISOString();
  for (const f of files) {
    const same = (txt: string) => JSON.stringify(supportsOf(JSON.parse(txt) as FileState['raw'])) === JSON.stringify(supportsOf(f.raw));
    if (f.before !== '' && same(f.before) && 'supports_checked_at' in JSON.parse(f.before)) continue;
    const raw = { ...f.raw };
    const body = { ...raw };
    delete (body as Record<string, unknown>).networks;
    delete (body as Record<string, unknown>).supports_checked_at;
    const next = { ...body, supports_checked_at: now, networks: raw.networks };
    // keep $comment and checked_at first: object spread preserves their order
    writeFileSync(f.path, pretty(next));
  }
}

function supportsOf(raw: FileState['raw']): unknown[] {
  const nets = Array.isArray(raw.networks) ? (raw.networks as Group[]) : Object.values(raw.networks as Record<string, Group>);
  return nets.flatMap((n) => n.endpoints.map((e) => [e.url, e.supports ?? null]));
}

// ---------------------------------------------------------------- needs, matrix, summary

type Need = { method: string; cap: string; min: number; optional: boolean };

function parseNeed(kind: string, raw: string): Need {
  const optional = raw.startsWith('?');
  const m = /^\??(.+?)(?:>=(\d+))?$/.exec(raw)!;
  const method = m[1]!;
  const cap = methods.kinds[kind]?.methods[method];
  if (!cap) throw new Error(`needs.json: ${method} is not in methods.json for kind ${kind}`);
  return { method, cap, min: m[2] ? Number(m[2]) : 1, optional };
}

const KINDS = Object.keys(methods.kinds);
const kindsOf = (e: NeedEntry): string[] => Object.keys(e).filter((k) => KINDS.includes(k));

const works = (e: Endpoint, ns: Need[]) => ns.every((n) => Number(e.supports?.[n.cap] ?? 0) >= n.min);

type Row = { api: string; kind: string; main: string; mainCount: number; nets: number; okNets: number; zero: string[]; optional: string };

function evaluate(groups: Group[]): Row[] {
  const rows: Row[] = [];
  for (const [api, entry] of Object.entries(needs)) {
    for (const kind of kindsOf(entry)) {
      const all = (entry[kind] as string[]).map((r) => parseNeed(kind, r));
      const required = all.filter((n) => !n.optional);
      const opt = all.filter((n) => n.optional);
      let nets = groups.filter((g) => g.kind === kind && (!entry.networks || entry.networks.includes(g.network)));
      const main = entry.main && nets.some((g) => g.network === entry.main) ? entry.main : methods.main[kind]!;
      // Esplora and bitcoin-rpc share network names; one group per (network, kind).
      nets = [...new Map(nets.map((g) => [`${g.network}|${g.kind}`, g])).values()];
      const counts = nets.map((g) => ({ g, n: g.endpoints.filter((e) => works(e, required)).length }));
      const mainCount = counts.find((c) => c.g.network === main)?.n ?? 0;
      const optOk = opt.length ? nets.find((g) => g.network === main)?.endpoints.filter((e) => works(e, opt)).length ?? 0 : -1;
      rows.push({
        api, kind, main, mainCount, nets: counts.length,
        okNets: counts.filter((c) => c.n > 0).length,
        zero: counts.filter((c) => c.n === 0).map((c) => c.g.network),
        optional: optOk >= 0 ? `${opt.map((o) => o.method).join(',')}: ${optOk} on ${main}` : '',
      });
    }
  }
  return rows;
}

const pad = (s: string | number, n: number) => String(s).padEnd(n);

function printMatrix(groups: Group[], rows: Row[]): void {
  console.log('\nCapability matrix: endpoints that support each capability, per network');
  for (const kind of KINDS) {
    const spec = methods.kinds[kind]!;
    const caps = [...Object.keys(spec.probes), ...Object.keys(spec.ranges ?? {}), ...(spec.batch ? ['batch'] : [])];
    console.log(`\n${kind}`);
    console.log(pad('network', 20) + pad('endpoints', 10) + caps.map((c) => pad(c, 14)).join(''));
    for (const g of groups.filter((x) => x.kind === kind)) {
      const cell = (c: string) => {
        if (spec.ranges?.[c]) return `max ${Math.max(0, ...g.endpoints.map((e) => Number(e.supports?.[c] ?? 0)))}`;
        return String(g.endpoints.filter((e) => Number(e.supports?.[c] ?? 0) > 0).length);
      };
      console.log(pad(g.network, 20) + pad(g.endpoints.length, 10) + caps.map((c) => pad(cell(c), 14)).join(''));
    }
  }
  console.log('\nAPI matrix: endpoints on the main network that serve every required method');
  console.log(pad('api', 26) + pad('kind', 13) + pad('main network', 18) + pad('on main', 9) + pad('networks ok', 13) + 'networks with none');
  for (const r of rows)
    console.log(pad(r.api, 26) + pad(r.kind, 13) + pad(r.main, 18) + pad(r.mainCount, 9) + pad(`${r.okNets}/${r.nets}`, 13) + (r.zero.join(' ') || '-'));
  const opt = rows.filter((r) => r.optional);
  if (opt.length) {
    console.log('\nNice to have (does not fail the check)');
    for (const r of opt) console.log(`${r.api}: ${r.optional}`);
  }
}

function printSummary(groups: Group[], rows: Row[]): void {
  console.log('\nAPIs with no working public endpoint, per network');
  const byNet = new Map<string, string[]>();
  for (const r of rows)
    for (const n of r.zero) {
      const key = `${n} (${r.kind})`;
      byNet.set(key, [...(byNet.get(key) ?? []), r.api]);
    }
  if (byNet.size === 0) console.log('none');
  for (const [net, apis] of [...byNet].sort()) {
    const g = groups.find((x) => `${x.network} (${x.kind})` === net);
    const empty = g && g.endpoints.length === 0 ? ' [no endpoint listed]' : '';
    console.log(`${net}${empty}: ${apis.length} APIs: ${apis.join(', ')}`);
  }
}

// ---------------------------------------------------------------- consistency with apis.json and the code

function codeMethods(): Map<string, string> {
  const found = new Map<string, string>();
  const walk = (dir: string) => {
    for (const name of readdirSync(dir)) {
      const p = join(dir, name);
      if (statSync(p).isDirectory()) {
        if (name !== 'target' && name !== 'node_modules' && name !== 'tests') walk(p);
      } else if (name.endsWith('.rs') && dir.includes('/src')) {
        const text = readFileSync(p, 'utf8');
        for (const m of text.matchAll(/\.rpc\(\s*[^,()]+,\s*"([A-Za-z0-9_:]+)"/g)) found.set(m[1]!, p.replace(`${ROOT}/`, ''));
      }
    }
  };
  for (const pkg of readdirSync(join(ROOT, 'packages'))) {
    const src = join(ROOT, 'packages', pkg, 'core');
    if (existsSync(src)) walk(src);
  }
  return found;
}

function consistency(): string[] {
  const errors: string[] = [];
  const catalog = readJson<{ apis: { id: string; dependencies?: string[] }[] }>(join(ROOT, 'packages/catalog/apis.json')).apis;
  const rpcApis = catalog.filter((a) => a.dependencies?.includes('RPC')).map((a) => a.id);
  for (const id of rpcApis) if (!needs[id]) errors.push(`needs.json: no entry for ${id} (it has the RPC dependency in apis.json)`);
  for (const id of Object.keys(needs)) if (!rpcApis.includes(id)) errors.push(`needs.json: ${id} has no RPC dependency in apis.json`);
  const declared = new Set<string>();
  for (const e of Object.values(needs)) for (const k of kindsOf(e)) for (const r of e[k] as string[]) declared.add(`${k}|${r.replace(/^\?/, '').replace(/>=\d+$/, '')}`);
  for (const [method, file] of codeMethods()) {
    const kind = KINDS.find((k) => methods.kinds[k]!.methods[method]);
    if (!kind) errors.push(`${file}: calls ${method}, which is not in methods.json`);
    else if (!declared.has(`${kind}|${method}`)) errors.push(`${file}: calls ${method}, which no API lists in needs.json`);
  }
  for (const e of Object.values(needs)) for (const k of kindsOf(e)) for (const r of e[k] as string[]) parseNeed(k, r);
  return errors;
}

// ---------------------------------------------------------------- main

async function main(): Promise<void> {
  const files = loadFiles();
  const errors = consistency();
  if (!CHECK || LIVE) {
    await probeAll(files);
    if (!DRY && !CHECK) writeFiles(files);
  }
  const groups = files.flatMap((f) => f.groups);
  const rows = evaluate(groups);
  printMatrix(groups, rows);
  printSummary(groups, rows);
  if (!CHECK) {
    if (errors.length) console.log(`\nWarnings:\n${errors.join('\n')}`);
    if (!DRY) console.log('\nwrote supports flags to packages/catalog/rpc');
    return;
  }
  for (const r of rows) if (r.mainCount === 0) errors.push(`${r.api}: no working endpoint for ${r.kind} on ${r.main}`);
  const untested = groups.flatMap((g) => g.endpoints).filter((e) => !e.supports).length;
  if (untested && !LIVE) errors.push(`${untested} endpoints have no flags yet: run bun run rpc:test`);
  if (errors.length) {
    console.error(`\nrpc check failed:\n${errors.join('\n')}`);
    process.exit(1);
  }
  console.log('\nrpc check passed');
}

await main();
