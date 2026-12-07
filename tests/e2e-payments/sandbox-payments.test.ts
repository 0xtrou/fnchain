/**
 * Payment e2e against the Polar sandbox (fake money, test card 4242). Run it with
 * `bun run test:payments`, which starts the local stack with --polar-sandbox and forwards the
 * sandbox webhooks to the local billing Worker with `polar webhook listen`.
 *
 * The flow: sign in, buy PRO monthly on Polar's hosted checkout, the order.paid webhook grants
 * the plan, API calls spend it, a failed call is free, a top-up adds prepaid credits, the yearly
 * price carries the promotion, cancelling ends the plan at the period end, and an account with
 * no credits pays through the pay link of its 402 and can call again.
 */
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
import { checkoutOf, payCheckout } from './polar';

const ROOT = resolve(import.meta.dir, '../..');
const ON = process.env.SNAPFZZ_PAYMENTS_E2E === '1';
const PORTS = { gateway: 8787, identity: 8788, billing: 8789 } as const;
const url = (n: keyof typeof PORTS) => `http://127.0.0.1:${PORTS[n]}`;
const plans = JSON.parse(readFileSync(join(ROOT, 'packages/pricing/plans.json'), 'utf8')).plans as { id: string; credits_month: number }[];
const tiers = JSON.parse(readFileSync(join(ROOT, 'packages/pricing/credit-tiers.json'), 'utf8')).tiers as { id: string; credits: string | null }[];
/** Credit strings (`"2999.995"`, ADR-029) and whole-credit config numbers as integer millicredits. */
function mc(c: string | number | null | undefined): number {
  if (typeof c === 'number') return c * 1000;
  const m = /^(-?)(\d+)(?:\.(\d{1,3}))?$/.exec(c ?? '');
  if (!m) throw new Error(`not a credit amount: ${JSON.stringify(c)}`);
  const v = Number(m[2]) * 1000 + Number((m[3] ?? '').padEnd(3, '0'));
  return m[1] ? -v : v;
}
const PRO = mc(plans.find((p) => p.id === 'pro')?.credits_month ?? 0);
const INSTANT = mc(tiers.find((t) => t.id === 'instant')?.credits ?? '0');
const TOPUP = 1_000;
const TX = '0x02f8b001078459682f008506fc23ac0082fde894a0b86991c6218b36c1d19d4a2e9eb0ce3606eb4880b844a9059cbb000000000000000000000000000000000000000000000000000000000000dead00000000000000000000000000000000000000000000000000000000000003e8c080a0494b0c0692c06f6b5cf7110f6b0dbe9b9c92677b9b47dc1bf5dd84df5b5713c5a0594c74aba079c68cf42a60541fd3eac9992e0f0d66e051881968c7824353c43c';

type Reply = { status: number; json: any; text: string };
async function http(base: string, path: string, o: { token?: string; body?: unknown; headers?: Record<string, string> } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  if (o.body !== undefined) headers['Content-Type'] = 'application/json';
  const res = await fetch(`${base}${path}`, { method: o.body === undefined ? 'GET' : 'POST', headers, body: o.body === undefined ? undefined : JSON.stringify(o.body) });
  const text = await res.text();
  let json: any = null;
  try {
    json = JSON.parse(text);
  } catch {
    // not JSON: callers read `text`
  }
  return { status: res.status, json, text };
}

/** Wait until `check` returns a value (webhooks arrive a few seconds after the payment). */
async function until<T>(what: string, check: () => Promise<T | undefined>, ms = 90_000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = await check();
    if (v !== undefined) return v;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await Bun.sleep(2000);
  }
}

type Account = { session: string; key: string };
/** Polar refuses addresses on domains without mail, so accounts use a disposable inbox domain. */
async function newAccount(): Promise<Account> {
  const email = `snapfzz-e2e-${Date.now()}-${randomBytes(3).toString('hex')}@mailinator.com`;
  const browser = randomBytes(32).toString('hex');
  const ip = `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': ip } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const session = (await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': ip } })).json.session_token as string;
  const key = (await http(url('identity'), '/v1/keys', { token: session, body: { name: 'payments e2e', mode: 'live' } })).json.secret as string;
  return { session, key };
}
/** `GET /v1/billing` with the live balance in millicredits. */
const billing = async (a: Account) => {
  const j = (await http(url('billing'), '/v1/billing', { token: a.session })).json;
  for (const k of ['monthly', 'bonus', 'prepaid', 'total'] as const) j.balance[k] = mc(j.balance[k]);
  return j;
};
const callApi = (key: string, tx: string) =>
  fetch(`${url('gateway')}/v1/evm/tx/decode`, { method: 'POST', headers: { Authorization: `Bearer ${key}`, 'Content-Type': 'application/json' }, body: JSON.stringify({ tx }) });

describe.skipIf(!ON)('payments through the Polar sandbox', () => {
  let a: Account;
  let monthly = 0;

  test('1. buy PRO monthly on Polar; order.paid grants the plan', async () => {
    a = await newAccount();
    expect((await billing(a)).balance.total).toBe(0);
    const q = await http(url('billing'), '/v1/billing/quote', { token: a.session, body: { plan_id: 'pro', billing: 'month' } });
    const co = await http(url('billing'), '/v1/billing/checkout', { token: a.session, body: { plan_id: 'pro', billing: 'month' } });
    expect(co.status, co.text).toBe(200);
    expect(new URL(co.json.checkout_url).host).toBe('sandbox.polar.sh');
    expect((await checkoutOf(co.json.checkout_url)).total_amount).toBe(q.json.total_usd_cents);
    await payCheckout(co.json.checkout_url);
    const b = await until('the PRO plan', async () => {
      const s = await billing(a);
      return s.subscription?.status === 'active' ? s : undefined;
    });
    expect(b.subscription.plan_id).toBe('pro');
    expect(b.balance.monthly).toBe(PRO);
    monthly = b.balance.monthly;
    const orders = await http(url('billing'), '/v1/billing/orders', { token: a.session });
    expect(orders.json.orders.find((o: any) => o.id === co.json.order_id).status).toBe('paid');
  }, 240_000);

  test('2. a call spends credits; a failed call is free', async () => {
    const ok = await callApi(a.key, TX);
    expect(ok.status).toBe(200);
    expect(mc(ok.headers.get('x-credits-used'))).toBe(INSTANT);
    const bad = await callApi(a.key, '0xzz');
    expect(bad.status).toBe(400);
    expect(bad.headers.get('x-credits-used') ?? '0').toBe('0');
    const b = await until('the spend', async () => {
      const s = await billing(a);
      return s.balance.monthly === monthly - INSTANT ? s : undefined;
    }, 30_000);
    monthly = b.balance.monthly;
  }, 60_000);

  test('3. top-up of 1,000 credits adds prepaid credits', async () => {
    const t = await http(url('billing'), '/v1/billing/topup', { token: a.session, body: { credits: TOPUP } });
    expect(t.status, t.text).toBe(200);
    const c = await checkoutOf(t.json.checkout_url);
    expect(c.total_amount).toBe(t.json.amount_usd_cents ?? c.total_amount);
    await payCheckout(t.json.checkout_url);
    const b = await until('the prepaid credits', async () => {
      const s = await billing(a);
      return s.balance.prepaid === mc(TOPUP) ? s : undefined;
    });
    expect(b.balance.monthly).toBe(monthly);
  }, 240_000);

  test('4. the yearly checkout carries the yearly price and any running promotion', async () => {
    const q = await http(url('billing'), '/v1/billing/quote', { token: a.session, body: { plan_id: 'max', billing: 'year' } });
    const co = await http(url('billing'), '/v1/billing/checkout', { token: a.session, body: { plan_id: 'max', billing: 'year' } });
    expect(co.status, co.text).toBe(200);
    const c = await checkoutOf(co.json.checkout_url);
    expect(c.total_amount).toBe(q.json.total_usd_cents);
    expect(c.total_amount).toBeLessThan(q.json.list_usd_cents);
  }, 60_000);

  test('5. cancel: Polar confirms and the plan ends at the period end', async () => {
    const r = await http(url('billing'), '/v1/billing/cancel', { token: a.session, body: {} });
    expect(r.status, r.text).toBe(200);
    const b = await until('the cancellation', async () => {
      const s = await billing(a);
      return s.subscription?.cancel_at_period_end ? s : undefined;
    });
    expect(b.subscription.status).toBe('active');
    expect(b.balance.monthly).toBe(monthly);
  }, 120_000);

  test('6. no credits: the 402 pay link buys a plan and the call works', async () => {
    const z = await newAccount();
    const r = await callApi(z.key, TX);
    expect(r.status).toBe(402);
    const pay = (await r.json()).error.pay_url as string;
    const token = new URL(pay).pathname.split('/').pop() ?? '';
    expect((await http(url('billing'), `/v1/pay/${token}`)).status).toBe(200);
    const co = await http(url('billing'), `/v1/pay/${token}/checkout`, { body: {} });
    expect(co.status, co.text).toBe(200);
    await payCheckout(co.json.checkout_url);
    await until('credits from the pay link', async () => ((await billing(z)).balance.total > 0 ? true : undefined));
    expect((await callApi(z.key, TX)).status).toBe(200);
  }, 240_000);
});
