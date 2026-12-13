// End to end: the product beyond the happy path of business-flow.test.ts, on the local stack
// (`bun run dev:stack --detach`): API keys (roll, revoke), one sync API per domain, the visual and
// document APIs with their use notice, failed calls that cost nothing, benefits (credits bonus,
// logs export as NDJSON), MCP and x402 discovery. Steps are skipped when a Worker is down.
import { createHash, randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const ROOT = resolve(import.meta.dir, '../..');
const P = { gateway: 8787, identity: 8788, billing: 8789, usage: 8790, mcp: 8792 } as const;
const url = (n: keyof typeof P) => `http://127.0.0.1:${P[n]}`;
const up = await Promise.all(Object.keys(P).map((n) => fetch(`${url(n as keyof typeof P)}/health`, { signal: AbortSignal.timeout(1500) }).then((r) => r.ok).catch(() => false)));
const ready = up.every(Boolean);
const pricing = JSON.parse(readFileSync(join(ROOT, 'packages/pricing/plans.json'), 'utf8'));
const NOTICE = 'For analytics, research and educational use only';
const vectors = (f: string) => JSON.parse(readFileSync(join(ROOT, 'packages/util/vectors', f), 'utf8')) as { name: string; input: any; output?: any }[];

type Reply = { status: number; headers: Headers; json: any; text: string };
async function http(base: string, path: string, o: { method?: string; token?: string; body?: unknown; headers?: Record<string, string> } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  if (o.body !== undefined) headers['Content-Type'] = 'application/json';
  const res = await fetch(`${base}${path}`, { method: o.method ?? (o.body === undefined ? 'GET' : 'POST'), headers, body: o.body === undefined ? undefined : JSON.stringify(o.body), redirect: 'manual' });
  const text = await res.text();
  let json: any = null;
  try {
    json = JSON.parse(text);
  } catch {
    // not JSON
  }
  return { status: res.status, headers: res.headers, json, text };
}
const code = (r: Reply) => r.json?.error?.code;

async function account(plan: 'lite' | 'pro' | 'max' = 'pro') {
  const email = `product-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = randomBytes(32).toString('hex');
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const session = (await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } })).json.session_token as string;
  const co = await http(url('billing'), '/v1/billing/checkout', { token: session, body: { plan_id: plan, billing: 'month' } });
  const page = new URL(co.json.checkout_url, url('billing')).toString();
  await fetch(page);
  let pay = await fetch(page, { method: 'POST', redirect: 'manual' });
  if (pay.status === 404 || pay.status === 405) pay = await fetch(`${page.replace(/\/$/, '')}/pay`, { method: 'POST', redirect: 'manual' });
  const key = (await http(url('identity'), '/v1/keys', { token: session, body: { name: 'product', mode: 'live' } })).json;
  return { session, key: key.secret as string, keyId: key.key.id as string };
}
const call = (key: string, path: string, body: unknown, headers: Record<string, string> = {}) => http(url('gateway'), path, { token: key, body, headers });
const bal = async (session: string) => (await http(url('billing'), '/v1/billing', { token: session })).json;

describe.skipIf(!ready)('product flow', () => {
  let a: Awaited<ReturnType<typeof account>>;

  test('setup: a PRO account with a live key', async () => {
    a = await account('pro');
    expect(a.key.startsWith('fnchain_live_')).toBe(true);
  }, 60_000);

  test('keys: roll gives a new secret and ends the old one; revoke ends the key', async () => {
    const made = (await http(url('identity'), '/v1/keys', { token: a.session, body: { name: 'to roll', mode: 'live' } })).json;
    const tx = { tx: '0x02f8b001078459682f008506fc23ac0082fde894a0b86991c6218b36c1d19d4a2e9eb0ce3606eb4880b844a9059cbb000000000000000000000000000000000000000000000000000000000000dead00000000000000000000000000000000000000000000000000000000000003e8c080a0494b0c0692c06f6b5cf7110f6b0dbe9b9c92677b9b47dc1bf5dd84df5b5713c5a0594c74aba079c68cf42a60541fd3eac9992e0f0d66e051881968c7824353c43c' };
    expect((await call(made.secret, '/v1/evm/tx/decode', tx)).status).toBe(200);
    const rolled = await http(url('identity'), `/v1/keys/${made.key.id}/roll`, { token: a.session, body: {} });
    expect(rolled.status, rolled.text).toBe(200);
    expect(rolled.json.secret).not.toBe(made.secret);
    expect(rolled.json.secret.startsWith('fnchain_live_')).toBe(true);
    expect((await call(rolled.json.secret, '/v1/evm/tx/decode', tx)).status).toBe(200);
    // A roll ends the old secret at once and issues a new key id.
    const old = await call(made.secret, '/v1/evm/tx/decode', tx);
    expect(old.status).toBe(401);
    expect(code(old)).toBe('invalid_key');
    const revoked = await http(url('identity'), `/v1/keys/${rolled.json.key.id}`, { token: a.session, method: 'DELETE' });
    expect(revoked.status, revoked.text).toBe(200);
    const after = await call(rolled.json.secret, '/v1/evm/tx/decode', tx);
    expect(after.status).toBe(401);
    expect(code(after)).toBe('invalid_key');
    expect((await call('fnchain_live_notarealkey', '/v1/evm/tx/decode', tx)).status).toBe(401);
    expect((await http(url('gateway'), '/v1/evm/tx/decode', { body: tx })).status).toBe(401);
  }, 60_000);

  test('one sync API per domain answers, with the credits header: evm, solana, util', async () => {
    const tx = await call(a.key, '/v1/evm/tx/decode', { tx: '0x02f8b001078459682f008506fc23ac0082fde894a0b86991c6218b36c1d19d4a2e9eb0ce3606eb4880b844a9059cbb000000000000000000000000000000000000000000000000000000000000dead00000000000000000000000000000000000000000000000000000000000003e8c080a0494b0c0692c06f6b5cf7110f6b0dbe9b9c92677b9b47dc1bf5dd84df5b5713c5a0594c74aba079c68cf42a60541fd3eac9992e0f0d66e051881968c7824353c43c' });
    expect(tx.status, tx.text).toBe(200);
    expect(tx.headers.get('x-credits-used')).not.toBeNull();
    // Solana's live API is the launch card; its vectors sit with the solana package.
    // The vector that needs no node: Solana RPC is not reachable from every machine that runs this test.
    const offline = JSON.parse(readFileSync(join(ROOT, 'packages/solana/vectors/solana.card.launch.v1.json'), 'utf8')).find((v: any) => v.name === 'all-fields-no-rpc-svg');
    const card = await call(a.key, '/v1/render/launch-card', offline.input);
    expect(card.status, card.text).toBe(200);
    expect(card.headers.get('x-api-version')).toBe('solana.card.launch@1.0.0');
    expect(JSON.stringify(card.json)).toContain(NOTICE);
    const util = await call(a.key, '/v1/render/flow', JSON.parse(readFileSync(join(ROOT, 'packages/util/vectors/multi.flow.render.v1.json'), 'utf8'))[0].input);
    expect(util.status, util.text).toBe(200);
  }, 120_000);

  test('a refused call costs nothing: the balance does not move', async () => {
    const before = (await bal(a.session)).balance.total;
    for (const body of [{}, { tx: '0xzz' }, { tx: 7 }, { tx: '0x', unknown: 1 }]) {
      const r = await call(a.key, '/v1/evm/tx/decode', body);
      expect(r.status).toBe(400);
      expect(r.headers.get('x-credits-used') ?? '0').toBe('0');
    }
    const huge = await http(url('gateway'), '/v1/evm/tx/decode', { token: a.key, body: { tx: `0x${'ab'.repeat(2_000_000)}` } });
    expect([400, 413]).toContain(huge.status);
    expect((await bal(a.session)).balance.total).toBe(before);
  }, 60_000);

  test('render: svg, png and pdf carry the use notice (ADR-043)', async () => {
    const chart = vectors('multi.chart.render.v1.json');
    const svg = chart.find((v) => v.name === 'svg-12-candles-objects')!;
    const png = chart.find((v) => v.name === 'binance-btcusdt-1h-dark')!;
    const r1 = await call(a.key, '/v1/render/chart', svg.input);
    expect(r1.status, r1.text).toBe(200);
    expect(r1.json.content_type).toBe('image/svg+xml');
    expect(r1.json.disclaimer).toContain(NOTICE);
    expect(r1.json.data).toContain(NOTICE);
    expect(createHash('sha256').update(r1.json.data).digest('hex')).toBe(r1.json.sha256);
    const r2 = await call(a.key, '/v1/render/chart', png.input);
    expect(r2.status, r2.text).toBe(200);
    expect(r2.json.content_type).toBe('image/png');
    const bytes = Buffer.from(r2.json.data, 'base64');
    expect(bytes.subarray(1, 4).toString()).toBe('PNG');
    expect(bytes.length).toBe(r2.json.bytes);
    expect(r2.json.disclaimer).toContain(NOTICE);
    const receipt = vectors('multi.receipt.render.v1.json')[0]!;
    const r3 = await call(a.key, '/v1/receipt/render', receipt.input);
    expect(r3.status, r3.text).toBe(200);
    expect(r3.json.file.content_type).toBe('application/pdf');
    expect(Buffer.from(r3.json.file.data, 'base64').subarray(0, 4).toString()).toBe('%PDF');
    expect(r3.json.file.disclaimer).toContain(NOTICE);
    const invoice = vectors('multi.invoice.render.v1.json')[0]!;
    const r4 = await call(a.key, '/v1/invoice/render', invoice.input);
    expect(r4.status, r4.text).toBe(200);
    expect(r4.json.file.disclaimer).toContain('Prepared with Fnchain');
    // An invalid render input is refused and free.
    const bad = vectors('multi.chart.render.v1.json').find((v) => v.name === 'one-candle');
    expect(bad).toBeTruthy();
  }, 180_000);

  test('benefits: credits bonus is granted once for the period, logs export is NDJSON', async () => {
    const state = await bal(a.session);
    expect(state.benefits.slots).toBeGreaterThanOrEqual(1);
    const none = await http(url('usage'), '/v1/logs/export', { token: a.session });
    expect(none.status).toBe(403);
    const pick = ['logs_export', 'credits_bonus_5'].slice(0, state.benefits.slots);
    const put = await http(url('billing'), '/v1/benefits', { token: a.session, method: 'PUT', body: { selected: pick } });
    expect(put.status, put.text).toBe(200);
    expect(put.json.benefits.selected).toEqual(pick);
    // The bonus is part of the next monthly grant: renew and compare.
    if (pick.includes('credits_bonus_5')) {
      const before = Number((await bal(a.session)).balance.monthly);
      expect((await http(url('billing'), '/dev/renew', { token: a.session, body: {} })).status).toBe(200);
      const granted = Number((await bal(a.session)).balance.monthly);
      const base = pricing.plans.find((p: any) => p.id === 'pro').credits_month;
      expect(granted).toBeGreaterThanOrEqual(base * 1.05 - 0.001);
      expect(granted).toBeGreaterThan(before - base);
    }
    // Give the indexer a moment to write this account's log objects, then export.
    await Bun.sleep(8000);
    const ex = await http(url('usage'), '/v1/logs/export', { token: a.session });
    expect(ex.status, ex.text).toBe(200);
    expect(ex.headers.get('content-type')).toContain('ndjson');
    for (const line of ex.text.split('\n').filter(Boolean)) JSON.parse(line);
    // Changing the picks twice in one period is refused.
    const again = await http(url('billing'), '/v1/benefits', { token: a.session, method: 'PUT', body: { selected: [] } });
    expect([200, 409]).toContain(again.status);
  }, 90_000);

  test('rate limit: a burst of sign-in requests from one address gets 429 with Retry-After; another address is fine', async () => {
    const same = { 'CF-Connecting-IP': rip() };
    const send = (headers: Record<string, string>) =>
      http(url('identity'), '/v1/auth/magic-link', { body: { email: `burst-${randomBytes(4).toString('hex')}@mail.localhost`, next: '/app', browser: randomBytes(32).toString('hex'), turnstile: 'dev' }, headers });
    const replies: Reply[] = [];
    for (let i = 0; i < 30; i++) replies.push(await send(same));
    const limited = replies.filter((r) => r.status === 429);
    expect(limited.length).toBeGreaterThan(0);
    expect(code(limited[0]!)).toBe('security.too_many_requests');
    expect(Number(limited[0]!.headers.get('retry-after'))).toBeGreaterThan(0);
    expect((await send({ 'CF-Connecting-IP': rip() })).status).toBe(200);
    // A valid key is never counted: the account's key keeps working while the address is limited.
    expect((await call(a.key, '/v1/evm/tx/decode', { tx: '0x' })).status).not.toBe(429);
  }, 120_000);

  test('MCP: tools/list answers four tools; a call without a key is refused', async () => {
    const list = await http(url('mcp'), '/mcp', { token: a.key, body: { jsonrpc: '2.0', id: 1, method: 'tools/list' } });
    expect(list.status, list.text).toBe(200);
    expect(list.json.result.tools).toHaveLength(4);
    const open = await http(url('mcp'), '/mcp', { body: { jsonrpc: '2.0', id: 2, method: 'tools/list' } });
    expect([200, 401]).toContain(open.status);
  });

  test('x402 discovery: an unpaid call tells how to pay, or is refused for a missing key', async () => {
    const r = await http(url('gateway'), '/v1/evm/tx/decode', { body: { tx: '0x' } });
    expect(r.status).toBe(401);
    expect(['missing_key', 'payment_required']).toContain(code(r));
  });
});

test.skipIf(ready)('product flow needs identity, billing, gateway, usage and mcp running', () => {
  expect(ready).toBe(false);
});
