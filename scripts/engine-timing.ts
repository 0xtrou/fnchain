// Time every synchronous engine API over HTTP: golden vectors and inputs near the limits.
//
//   cargo run -q --release -p snapfzz-engine-host -- cases > cases.json
//   bun scripts/engine-timing.ts cases.json http://127.0.0.1:8791 <INTERNAL_SECRET> [runs]
//
// Run it against `bunx wrangler dev` in packages/evm/workers/chain (workerd, the number that
// matters on the Workers Free plan, about 10 ms of CPU per call) and against the engine host
// (`snapfzz-engine-host serve`). workerd does not advance its clock while it computes, so the
// time is measured from outside (`worst_case_median` is the slowest input's median; `max` is one noisy run); `overhead` is the median of the cheapest API and is subtracted.
// Jobs (`job: true`) are skipped: they run through `bench` on the host and the jobs Worker.
import { createHash, createHmac } from 'node:crypto';
import { readFileSync } from 'node:fs';

type Case = { name: string; input: unknown };
type Entry = { api: string; id: string; major: number; job: boolean; cases: Case[] };

const [file, base, secret, runsArg] = process.argv.slice(2);
if (!file || !base || !secret) {
  console.error('usage: bun scripts/engine-timing.ts <cases.json> <base-url> <INTERNAL_SECRET> [runs]');
  process.exit(2);
}
const runs = Number(runsArg ?? 5);
const entries: Entry[] = JSON.parse(readFileSync(file, 'utf8'));

function sign(body: string): string {
  const ts = Date.now();
  const message = `${ts}\nPOST\n/internal/call\n\n${createHash('sha256').update(body).digest('hex')}`;
  return `${ts}.${createHmac('sha256', secret!).update(message).digest('hex')}`;
}

async function once(e: Entry, input: unknown): Promise<number> {
  const body = JSON.stringify(input);
  const started = performance.now();
  const res = await fetch(`${base}/internal/call`, {
    method: 'POST',
    headers: {
      'content-type': 'application/json',
      'x-snapfzz-internal': sign(body),
      'x-snapfzz-api-id': e.id,
      'x-snapfzz-api-version': String(e.major),
    },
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
