// Time every synchronous engine API over HTTP: golden vectors and inputs near the limits.
//
//   cargo run -q --release -p snapfzz-engine-host -- cases > cases.json
//   bun scripts/engine-timing.ts cases.json http://127.0.0.1:8791 <INTERNAL_SECRET> [runs] [--host]
//
// `--host` signs like a Worker calling the engine host (ADR-047: v2, headers and a nonce);
// without it the request is signed like a Worker-to-Worker call.
//
// Run it against `bunx wrangler dev` in packages/evm/workers/chain (workerd, the number that
// matters on the Workers Free plan, about 10 ms of CPU per call) and against the engine host
// (`snapfzz-engine-host serve`). workerd does not advance its clock while it computes, so the
// time is measured from outside (`worst_case_median` is the slowest input's median; `max` is one noisy run); `overhead` is the median of the cheapest API and is subtracted.
// Jobs (`job: true`) are skipped: they run through `bench` on the host and the jobs Worker.
import { createHash, createHmac, randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';

type Case = { name: string; input: unknown };
type Entry = { api: string; id: string; major: number; job: boolean; cases: Case[] };

const host = process.argv.includes('--host');
const [file, base, secret, runsArg] = process.argv.slice(2).filter((a) => a !== '--host');
if (!file || !base || !secret) {
  console.error('usage: bun scripts/engine-timing.ts <cases.json> <base-url> <INTERNAL_SECRET> [runs] [--host]');
  process.exit(2);
}
const runs = Number(runsArg ?? 5);
const entries: Entry[] = JSON.parse(readFileSync(file, 'utf8'));

/** Headers the host signature covers, in order (snapfzz_shared_core::hostsig::SIGNED_HEADERS). */
const SIGNED_HEADERS = ['x-snapfzz-api-id', 'x-snapfzz-api-version', 'x-snapfzz-white-label', 'x-request-id'];

function signV1(key: string, ts: number, body: string): string {
  const message = `${ts}\nPOST\n/internal/call\n\n${createHash('sha256').update(body).digest('hex')}`;
  return `${ts}.${createHmac('sha256', key).update(message).digest('hex')}`;
}

/** The v2 value (hostsig.rs `known_answer` builds the same message). */
function signV2(key: string, ts: number, nonce: string, headers: Record<string, string>, body: string): string {
  const digest = createHash('sha256').update(body).digest('hex');
  let message = `snapfzz-host-v2\n${ts}\n${nonce}\nPOST\n/internal/call\n\n${digest}\n`;
  for (const name of SIGNED_HEADERS) message += name in headers ? `${name}=${headers[name]!.trim()}\n` : `${name}\n`;
  return `v2.${ts}.${nonce}.${createHmac('sha256', key).update(message).digest('hex')}`;
}

function sign(body: string, headers: Record<string, string>): string {
  return host ? signV2(secret!, Date.now(), randomBytes(16).toString('hex'), headers, body) : signV1(secret!, Date.now(), body);
}

async function once(e: Entry, input: unknown): Promise<number> {
  const body = JSON.stringify(input);
  const started = performance.now();
  const api = { 'x-snapfzz-api-id': e.id, 'x-snapfzz-api-version': String(e.major) };
  const res = await fetch(`${base}/internal/call`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-snapfzz-internal': sign(body, api), ...api },
    body,
  });
  await res.arrayBuffer();
  return performance.now() - started;
}

const median = (xs: number[]) => {
  const s = [...xs].sort((a, b) => a - b);
  return s.length % 2 ? s[(s.length - 1) / 2]! : (s[s.length / 2 - 1]! + s[s.length / 2]!) / 2;
};

const rows: { api: string; median: number; worst: number; max: number }[] = [];
for (const e of entries.filter((x) => !x.job)) {
  const samples: number[] = [];
  const perCase: number[] = [];
  for (const c of e.cases) {
    await once(e, c.input); // warm up: the first call after a start compiles the module
    const own: number[] = [];
    for (let i = 0; i < runs; i++) own.push(await once(e, c.input));
    samples.push(...own);
    perCase.push(median(own));
  }
  if (samples.length === 0) continue;
  rows.push({ api: e.api, median: median(samples), worst: Math.max(...perCase), max: Math.max(...samples) });
}
const overhead = Math.min(...rows.map((r) => r.median));
console.log(`overhead (cheapest median): ${overhead.toFixed(2)} ms`);
console.log('api\tmedian_ms\tworst_case_median_ms\tmax_ms');
const ms = (n: number) => Math.max(n - overhead, 0).toFixed(2);
for (const r of rows.sort((a, b) => b.worst - a.worst)) {
  console.log(`${r.api}\t${ms(r.median)}\t${ms(r.worst)}\t${ms(r.max)}`);
}
