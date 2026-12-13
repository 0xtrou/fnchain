// End-to-end jobs flow against the running local stack: a queued API from submit to result,
// with credits held and then settled (governance/product/design/internal-contracts.md §8.1).
//
//   RPC_EVM_1=http://127.0.0.1:8545 bun run dev:stack --detach && bun test tests/e2e/jobs-flow.test.ts
//
// A step whose Workers are not running is skipped and says what it waits on.
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const ROOT = resolve(import.meta.dir, '../..');
const PORTS = { gateway: 8787, identity: 8788, billing: 8789, jobs: 8796 } as const;
type Name = keyof typeof PORTS;
const url = (n: Name) => `http://127.0.0.1:${PORTS[n]}`;

async function isUp(n: Name): Promise<boolean> {
  try {
    await fetch(`${url(n)}/`, { signal: AbortSignal.timeout(1500) });
    return true;
  } catch {
    return false;
  }
}
const up = Object.fromEntries(await Promise.all((Object.keys(PORTS) as Name[]).map(async (n) => [n, await isUp(n)]))) as Record<Name, boolean>;
const missing = (Object.keys(PORTS) as Name[]).filter((n) => !up[n]);
function step(name: string, fn: () => Promise<void>, timeout = 30_000) {
  if (missing.length > 0) test.skip(`${name} (waits on: ${missing.join(', ')})`, fn);
  else test(name, fn, timeout);
}

type Reply = { status: number; headers: Headers; json: any; text: string };
async function http(base: string, path: string, o: { method?: string; token?: string; body?: unknown; headers?: Record<string, string> } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  if (o.body !== undefined) headers['Content-Type'] = 'application/json';
  const res = await fetch(`${base}${path}`, {
    method: o.method ?? (o.body === undefined ? 'GET' : 'POST'),
    headers,
    body: o.body === undefined ? undefined : JSON.stringify(o.body),
    redirect: 'manual',
  });
  const text = await res.text();
  let json: any = null;
  try {
    json = JSON.parse(text);
  } catch {
    // not JSON: callers read `text`
  }
  return { status: res.status, headers: res.headers, json, text };
}

const MC = 1000;
const mc = (c: string): number => {
  const m = /^(\d+)(?:\.(\d{1,3}))?$/.exec(c);
  if (!m) throw new Error(`not a credit amount: ${c}`);
  return Number(m[1]) * MC + Number((m[2] ?? '').padEnd(3, '0'));
};

type Account = { session: string; liveKey: string };

async function account(plan: 'pro' | 'max'): Promise<Account> {
  const email = `jobs-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = randomBytes(32).toString('hex');
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const verify = await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
  const session = verify.json.session_token as string;
  const key = await http(url('identity'), '/v1/keys', { token: session, body: { name: 'jobs e2e', mode: 'live' } });
  const co = await http(url('billing'), '/v1/billing/checkout', { token: session, body: { plan_id: plan, billing: 'month' } });
  expect(co.status).toBe(200);
  const target = new URL(co.json.checkout_url, url('billing')).toString();
  await fetch(target, { redirect: 'manual' });
  let res = await fetch(target, { method: 'POST', redirect: 'manual' });
  if (res.status === 404 || res.status === 405) res = await fetch(`${target.replace(/\/$/, '')}/pay`, { method: 'POST', redirect: 'manual' });
  expect([200, 201, 204, 302, 303]).toContain(res.status);
  return { session, liveKey: key.json.secret as string };
}

const balance = async (a: Account): Promise<number> => mc((await http(url('billing'), '/v1/billing', { token: a.session })).json.balance.total);
const submit = (a: Account, path: string, body: unknown, headers: Record<string, string> = {}) =>
  http(url('gateway'), path, { token: a.liveKey, body, headers });

async function finished(a: Account, id: string, ms = 90_000): Promise<any> {
  const until = Date.now() + ms;
  for (;;) {
    const r = await http(url('gateway'), `/v1/jobs/${id}`, { token: a.liveKey });
    expect(r.status).toBe(200);
    if (['succeeded', 'failed', 'cancelled'].includes(r.json.status)) return r.json;
    if (Date.now() > until) throw new Error(`job ${id} did not finish: ${r.text}`);
    await Bun.sleep(1000);
  }
}

const vectors = JSON.parse(readFileSync(join(ROOT, 'packages/evm/vectors/evm.merkle.distribution.v1.json'), 'utf8'));
const five = vectors.find((v: any) => v.name === 'five-recipients-odd');
const MERKLE = '/v1/evm/merkle/distribution';
const HEAVY = mc('0.05');

describe('jobs flow (queue-r2)', () => {
  let pro: Account;
  let jobId = '';

  step('a PRO account submits a Merkle distribution and gets 202 with the credits held', async () => {
    pro = await account('pro');
    const before = await balance(pro);
    const r = await submit(pro, MERKLE, five.input, { 'Idempotency-Key': 'e2e-merkle-1' });
    expect(r.status, r.text).toBe(202);
    expect(r.json.status).toBe('queued');
    expect(r.json.poll).toBe(`/v1/jobs/${r.json.job_id}`);
    expect(r.json.priority).toBe(false);
    expect(r.headers.get('x-credits-used')).toBe('0.05');
    jobId = r.json.job_id;
    // The credits are held while the job waits, and kept once it succeeds.
    expect(await balance(pro)).toBeLessThanOrEqual(before - HEAVY + 0);
  });

  step('the same Idempotency-Key gives the same job and holds nothing more', async () => {
    const before = await balance(pro);
    const again = await submit(pro, MERKLE, five.input, { 'Idempotency-Key': 'e2e-merkle-1' });
    expect(again.status).toBe(202);
    expect(again.json.job_id).toBe(jobId);
    const other = await submit(pro, MERKLE, { rows: five.input.rows.slice(0, 2) }, { 'Idempotency-Key': 'e2e-merkle-1' });
    expect(other.status).toBe(409);
    expect(other.json.error.code).toBe('jobs.idempotency_conflict');
    expect(await balance(pro)).toBe(before);
  });

  step('the job succeeds with the golden summary and the golden result file', async () => {
    const job = await finished(pro, jobId);
    expect(job.status, JSON.stringify(job)).toBe('succeeded');
    expect(job.progress).toBe(100);
    expect(job.credits_used).toBe('0.05');
    expect(job.summary.root).toBe(five.output.root);
    expect(job.result.rows).toBe(five.output.leaf_count);
    const file = await fetch(`${url('gateway')}${job.result.url}`, { headers: { Authorization: `Bearer ${pro.liveKey}` } });
    expect(file.status).toBe(200);
    const lines = (await file.text()).trim().split('\n').map((l) => JSON.parse(l));
    expect(lines).toEqual(five.dataset);
  });

  step('the job is listed, and another account cannot read it', async () => {
    const list = await http(url('gateway'), '/v1/jobs', { token: pro.liveKey });
    expect(list.status).toBe(200);
    expect(list.json.jobs.map((j: any) => j.job_id)).toContain(jobId);
    const stranger = await account('pro');
    const r = await http(url('gateway'), `/v1/jobs/${jobId}`, { token: stranger.liveKey });
    expect(r.status).toBe(404);
    expect(r.json.error.code).toBe('jobs.not_found');
    const result = await http(url('gateway'), `/v1/jobs/${jobId}/result`, { token: stranger.liveKey });
    expect(result.status).toBe(404);
  });

  step('an input the API refuses is refused at submit and costs nothing', async () => {
    const before = await balance(pro);
    const dup = five.input.rows[0];
    const r = await submit(pro, MERKLE, { rows: [dup, dup] });
    expect(r.status).toBe(400);
    expect(r.json.error.code).toBe('evm.duplicate_recipient');
    expect(r.headers.get('x-credits-used')).toBe('0');
    expect(await balance(pro)).toBe(before);
  });

  step('a CSV upload feeds a job, and the result is the same as for inline rows', async () => {
    const csv = `address,amount\n${five.input.rows.map((x: any) => `${x.address},${x.amount}`).join('\n')}\n`;
    const up = await fetch(`${url('gateway')}/v1/uploads`, { method: 'POST', headers: { Authorization: `Bearer ${pro.liveKey}`, 'Content-Type': 'text/csv' }, body: csv });
    expect(up.status, await up.clone().text()).toBe(201);
    const { upload_id } = await up.json();
    const r = await submit(pro, MERKLE, { upload_id });
    expect(r.status, r.text).toBe(202);
    const job = await finished(pro, r.json.job_id);
    expect(job.status, JSON.stringify(job)).toBe('succeeded');
    expect(job.summary.root).toBe(five.output.root);
  });

  step('a job that fails while it runs gives the credits back', async () => {
    const before = await balance(pro);
    // evm:10 has no node configured on the dev stack, so the run fails after its retries.
    const r = await submit(pro, '/v1/evm/logs/export', {
      network: 'evm:10',
      addresses: ['0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed'],
      event: 'Transfer(address indexed from, address indexed to, uint256 value)',
      from_block: 1,
      to_block: 10,
    });
    expect(r.status, r.text).toBe(202);
    const job = await finished(pro, r.json.job_id, 150_000);
    // Where the machine has internet the public RPC directory serves evm:10 and the job runs (ADR-042):
    // then it is a paid success. Without it the job fails and everything held comes back.
    if (job.status === 'succeeded') return;
    expect(job.status).toBe('failed');
    expect(job.error.code).toBe('upstream_unavailable');
    expect(job.credits_used).toBe('0');
    expect(await balance(pro)).toBe(before);
  }, 180_000);

  step('a MAX account runs on the priority queue', async () => {
    const max = await account('max');
    const r = await submit(max, MERKLE, { rows: five.input.rows.slice(0, 1) });
    expect(r.status, r.text).toBe(202);
    expect(r.json.priority).toBe(true);
    const job = await finished(max, r.json.job_id);
    expect(job.status).toBe('succeeded');
    expect(job.priority).toBe(true);
  });

  step('the monthly Merkle perk makes one job free, and the next one is paid', async () => {
    const perk = await account('pro');
    const pick = await http(url('billing'), '/v1/benefits', { method: 'PUT', token: perk.session, body: { selected: ['merkle_monthly'] } });
    expect(pick.status, pick.text).toBe(200);
    const before = await balance(perk);
    const free = await submit(perk, MERKLE, { rows: five.input.rows });
    expect(free.status, free.text).toBe(202);
    expect(free.headers.get('x-credits-used')).toBe('0');
    expect((await finished(perk, free.json.job_id)).status).toBe('succeeded');
    expect(await balance(perk)).toBe(before);
    const paid = await submit(perk, MERKLE, { rows: five.input.rows.slice(0, 2) });
    expect(paid.status).toBe(202);
    expect(paid.headers.get('x-credits-used')).toBe('0.05');
    expect((await finished(perk, paid.json.job_id)).status).toBe('succeeded');
    expect(await balance(perk)).toBe(before - HEAVY);
  });
});
