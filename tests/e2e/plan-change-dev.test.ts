// End to end: plan changes with the dev payment provider on the local stack (`bun run dev:stack
// --detach`, ADR-049). The dev provider plays Polar's part with the same signed webhooks: an upgrade
// delivers the prorated `subscription_update` order, `POST /dev/renew` is the cycle. The Polar
// sandbox version is tests/e2e-payments/plan-change.test.ts. Skipped when billing is down or runs
// against the sandbox.
import { randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';

const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
const ROOT = resolve(import.meta.dir, '../..');
const P = { identity: 8788, billing: 8789 } as const;
const url = (n: keyof typeof P) => `http://127.0.0.1:${P[n]}`;
const up = await Promise.all(Object.keys(P).map((n) => fetch(`${url(n as keyof typeof P)}/health`, { signal: AbortSignal.timeout(1500) }).then((r) => r.ok).catch(() => false)));
const plans = JSON.parse(readFileSync(join(ROOT, 'packages/pricing/plans.json'), 'utf8')).plans as { id: string; credits_month: number }[];
const credits = (id: string) => (plans.find((p) => p.id === id)?.credits_month ?? 0) * 1000;
/** Credit strings as integer millicredits. */
const mc = (c: string) => {
  const [w, f = ''] = c.split('.');
  return Number(w) * 1000 + Number(f.padEnd(3, '0'));
};

type Reply = { status: number; json: any; text: string };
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
  return { status: res.status, json, text };
}

async function session(): Promise<string> {
  const email = `plan-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = randomBytes(32).toString('hex');
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  return (await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } })).json.session_token as string;
}

const devProvider =
  up.every(Boolean) &&
  !(await fetch(`${url('billing')}/dev/checkout/none`)
    .then((r) => r.text())
    .catch(() => 'billing.dev_payments_off')).includes('billing.dev_payments_off');

describe.skipIf(!devProvider)('plan changes with the dev provider', () => {
  let s = '';
  const state = async () => (await http(url('billing'), '/v1/billing', { token: s })).json;

  test('first plan by checkout; a second checkout is refused', async () => {
    s = await session();
    const co = await http(url('billing'), '/v1/billing/checkout', { token: s, body: { plan_id: 'lite', billing: 'month' } });
    expect(co.status, co.text).toBe(200);
    const page = new URL(co.json.checkout_url, url('billing')).toString();
    await fetch(`${page.split('?')[0]}/pay`, { method: 'POST', redirect: 'manual' });
    const b = await state();
    expect(b.subscription.plan_id).toBe('lite');
    expect(mc(b.balance.monthly)).toBe(credits('lite'));
    expect(b.scheduled_change).toBeNull();
    const again = await http(url('billing'), '/v1/billing/checkout', { token: s, body: { plan_id: 'pro', billing: 'month' } });
    expect(again.json.error.code).toBe('billing.has_subscription');
  }, 60_000);

  test('upgrade LITE to PRO: the quote, then the plan and the extra credits at once', async () => {
    const q = await http(url('billing'), '/v1/billing/plan-change/quote?plan_id=pro&billing=month', { token: s });
    expect(q.status, q.text).toBe(200);
    expect(q.json.direction).toBe('upgrade');
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: s, body: { plan_id: 'pro', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    expect(r.json.subscription.plan_id).toBe('pro');
    expect(r.json.plan_change.status).toBe('applied');
    const extra = mc(r.json.balance.monthly) - credits('lite');
    expect(Math.abs(extra - mc(q.json.extra_credits))).toBeLessThan(1000);
    const same = await http(url('billing'), '/v1/billing/plan-change', { token: s, body: { plan_id: 'pro', billing: 'month' } });
    expect(same.json.error.code).toBe('billing.already_subscribed');
  }, 60_000);

  test('downgrade waits for renewal, can be cancelled, and applies at the cycle', async () => {
    const before = await state();
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: s, body: { plan_id: 'lite', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    expect(r.json.subscription.plan_id).toBe('pro');
    expect(r.json.scheduled_change.plan_id).toBe('lite');
    expect(r.json.balance.monthly).toBe(before.balance.monthly);
    const c = await http(url('billing'), '/v1/billing/plan-change', { token: s, method: 'DELETE' });
    expect(c.json.scheduled_change).toBeNull();
    await http(url('billing'), '/v1/billing/plan-change', { token: s, body: { plan_id: 'lite', billing: 'month' } });
    const renewed = await http(url('billing'), '/dev/renew', { token: s, body: {} });
    expect(renewed.status, renewed.text).toBe(200);
    const b = await state();
    expect(b.subscription.plan_id).toBe('lite');
    expect(mc(b.balance.monthly)).toBe(credits('lite'));
    expect(b.scheduled_change).toBeNull();
  }, 60_000);
});
