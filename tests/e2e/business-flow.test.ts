// End-to-end business flow against the running local stack (`bun run dev:stack --detach`).
// Contract: governance/product/design/internal-contracts.md and console-api.md.
//
//   bun run dev:stack --detach && bun run test:e2e
//
// Every step names the Workers it needs. A step whose Workers are not running is skipped and
// says what it waits on, so the same file works on a partial stack and on the full one.
import { createHash, createHmac, randomBytes } from 'node:crypto';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const ROOT = resolve(import.meta.dir, '../..');
const PORTS = { gateway: 8787, identity: 8788, billing: 8789, usage: 8790, feedback: 8791, mcp: 8792, evm: 8793 } as const;
type Name = keyof typeof PORTS;
const url = (n: Name) => `http://127.0.0.1:${PORTS[n]}`;

const pricing = (f: string) => JSON.parse(readFileSync(join(ROOT, 'packages/pricing', f), 'utf8'));
const plans = pricing('plans.json');
const tiers: { id: string; credits: string | null }[] = pricing('credit-tiers.json').tiers;
const gacha = pricing('gacha.json');

/**
 * Credits on the wire are decimal strings with up to three decimals (ADR-029); config holds whole
 * credits as numbers. Both become integer millicredits here, so the test never does float math.
 */
const MC = 1000;
function mc(c: string | number | null | undefined): number {
  if (typeof c === 'number') return c * MC;
  const m = /^(-?)(\d+)(?:\.(\d{1,3}))?$/.exec(c ?? '');
  if (!m) throw new Error(`not a credit amount: ${JSON.stringify(c)}`);
  const v = Number(m[2]) * MC + Number((m[3] ?? '').padEnd(3, '0'));
  return m[1] ? -v : v;
}
/** Millicredits back to the credit string the platform sends. */
const credits = (n: number): string => {
  const sign = n < 0 ? '-' : '';
  const a = Math.abs(n);
  const frac = String(a % MC).padStart(3, '0').replace(/0+$/, '');
  return `${sign}${Math.floor(a / MC)}${frac ? `.${frac}` : ''}`;
};
const INSTANT = mc(tiers.find((t) => t.id === 'instant')?.credits ?? '0');

async function isUp(n: Name): Promise<boolean> {
  try {
    await fetch(`${url(n)}/`, { signal: AbortSignal.timeout(1500) });
    return true;
  } catch {
    return false;
  }
}
const up = Object.fromEntries(await Promise.all((Object.keys(PORTS) as Name[]).map(async (n) => [n, await isUp(n)]))) as Record<Name, boolean>;

/** A step that needs the Workers in `needs`; skipped, with the reason in its name, when one is down. */
function step(name: string, needs: Name[], fn: () => Promise<void>, timeout = 30_000) {
  const missing = needs.filter((n) => !up[n]);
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

const TX = '0x02f8b001078459682f008506fc23ac0082fde894a0b86991c6218b36c1d19d4a2e9eb0ce3606eb4880b844a9059cbb000000000000000000000000000000000000000000000000000000000000dead00000000000000000000000000000000000000000000000000000000000003e8c080a0494b0c0692c06f6b5cf7110f6b0dbe9b9c92677b9b47dc1bf5dd84df5b5713c5a0594c74aba079c68cf42a60541fd3eac9992e0f0d66e051881968c7824353c43c';
const SENDER = '0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266';

type Account = { email: string; session: string; testKey: string; liveKey: string };

/** Sign in with a fresh email (dev returns the link) and create a test key and a live key. */
async function newAccount(): Promise<Account> {
  const email = `e2e-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  // DEC-049: the link only works in the browser that asked for it.
  const browser = randomBytes(32).toString('hex');
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  expect(link.status).toBe(200);
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const verify = await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
  expect(verify.status).toBe(200);
  const session = verify.json.session_token as string;
  const key = async (mode: 'test' | 'live') => {
    const r = await http(url('identity'), '/v1/keys', { token: session, body: { name: `e2e ${mode}`, mode } });
    expect(r.status).toBe(201);
    return r.json.secret as string;
  };
  return { email, session, testKey: await key('test'), liveKey: await key('live') };
}

/** `GET /v1/billing` with every balance amount turned into millicredits. */
const balance = async (a: Account) => {
  const j = (await http(url('billing'), '/v1/billing', { token: a.session })).json;
  for (const b of [j.balance, j.test_balance]) {
    for (const k of ['monthly', 'bonus', 'prepaid', 'total'] as const) {
      expect(typeof b[k]).toBe('string');
      b[k] = mc(b[k]);
    }
  }
  return j;
};
const callApi = (key: string, body: unknown, headers: Record<string, string> = {}) =>
  http(url('gateway'), '/v1/evm/tx/decode', { token: key, body, headers });

/** Pay a dev-provider order: open the checkout page, then press "Pay" (console-api.md §4). */
async function payDevOrder(checkoutUrl: string) {
  const target = new URL(checkoutUrl, url('billing')).toString();
  const page = await fetch(target, { redirect: 'manual' });
  expect(page.status).toBe(200);
  let res = await fetch(target, { method: 'POST', redirect: 'manual' });
  if (res.status === 404 || res.status === 405) res = await fetch(`${target.replace(/\/$/, '')}/pay`, { method: 'POST', redirect: 'manual' });
  expect([200, 201, 204, 302, 303]).toContain(res.status);
}

/** The error body of FR-GW-5. */
const errorOf = (r: Reply) => r.json?.error ?? {};

// ---------------------------------------------------------------------------------------------
describe('EVM chain Worker, called directly (ADR-027)', () => {
  const secrets = existsSync(join(ROOT, '.dev-state/secrets.json')) ? JSON.parse(readFileSync(join(ROOT, '.dev-state/secrets.json'), 'utf8')) : {};
  const internal = async (id: string, major: string, body: unknown, signed = true) => {
    const path = '/internal/call';
    const ts = Date.now();
    // Same message as fnchain_shared_core::internal: ts, method, path, query, sha256(body).
    const bodyHash = createHash('sha256').update(JSON.stringify(body)).digest('hex');
    const mac = createHmac('sha256', secrets.INTERNAL_SECRET ?? '').update(`${ts}\nPOST\n${path}\n\n${bodyHash}`).digest('hex');
    const headers: Record<string, string> = { 'X-Fnchain-Api-Id': id, 'X-Fnchain-Api-Version': major };
    if (signed) headers['X-Fnchain-Internal'] = `${ts}.${mac}`;
    return http(url('evm'), path, { body, headers });
  };

  step('health lists every live API', ['evm'], async () => {
    const r = await http(url('evm'), '/health');
    expect(r.status).toBe(200);
    expect(r.json.domain).toBe('evm');
    expect(r.json.apis.length).toBeGreaterThanOrEqual(9);
    expect(r.json.apis).toContain('evm.tx.decode@1.0.0');
  });

  step('an unsigned call is refused', ['evm'], async () => {
    const r = await internal('evm.tx.decode', '1', { tx: TX }, false);
    expect(r.status).toBe(403);
    expect(errorOf(r).code).toBe('internal_only');
  });

  step('every golden vector without node calls gives the same answer over HTTP', ['evm'], async () => {
    const dir = join(ROOT, 'packages/evm/vectors');
    // Queued APIs (runtime queue-r2) run in the jobs Worker, not in a synchronous call.
    const queued = new Set<string>(JSON.parse(readFileSync(join(ROOT, 'packages/catalog/apis.json'), 'utf8')).apis.filter((a: any) => a.runtime === 'queue-r2').map((a: any) => a.id));
    let checked = 0;
    for (const f of readdirSync(dir).filter((x) => x.endsWith('.json'))) {
      const id = f.replace(/\.v1\.json$/, '');
      if (queued.has(id)) continue;
      // The compilers run in the toolchain container, which the dev stack does not start (its own docker test covers them).
      if (id === 'evm.source.compile' || id === 'evm.source.verify') continue;
      for (const v of JSON.parse(readFileSync(join(dir, f), 'utf8'))) {
        if (v.rpc) continue;
        const r = await internal(id, '1', v.input);
        if (v.output !== undefined) {
          expect(r.status, `${id} ${v.name}: ${r.text}`).toBe(200);
          expect(r.json, `${id} ${v.name}`).toEqual(v.output);
          expect(r.headers.get('x-api-version')).toBe(`${id}@1.0.0`);
        } else {
          expect(errorOf(r).code, `${id} ${v.name}`).toBe(v.error);
          expect(r.status).toBeGreaterThanOrEqual(400);
        }
        checked += 1;
      }
    }
    expect(checked).toBeGreaterThan(50);
  }, 120_000);

  step('a node-backed API fails cleanly without a node, or answers through the public directory (ADR-042)', ['evm'], async () => {
    const r = await internal('evm.sig.verify', '1', {
      kind: 'hash',
      hash: `0x${'11'.repeat(32)}`,
      signature: '0x1234',
      address: '0x5aAeb6053F3E94C9b9A09f33669435E7Ef1BeAed',
      network: 'evm:1',
    });
    // With no outbound network the public RPC directory is empty: a clean, retryable 503. With one,
    // the Worker finds a public node and answers.
    if (r.status === 200) return;
    expect(r.status).toBe(503);
    expect(errorOf(r).code).toBe('upstream_unavailable');
  });
});

// ---------------------------------------------------------------------------------------------
describe('business flow', () => {
  let acct: Account;
  let okRequestId = '';
  let feedbackUrl = '';
  let creditsBefore = 0;
  let okCalls = 0;
  let failedCalls = 0;

  // 1 ------------------------------------------------------------------------------------------
  step('1. magic link, verify, session', ['identity'], async () => {
    const email = `e2e-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
    const browser = randomBytes(32).toString('hex');
    const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
    expect(link.status).toBe(200);
    expect(link.json.sent).toBe(true);
    expect(link.json.dev_link).toContain('/auth/callback?token=');
    const token = new URL(link.json.dev_link).searchParams.get('token');
    const verify = await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
    expect(verify.status).toBe(200);
    expect(verify.json.new_account).toBe(true);
    expect(verify.json.account.email).toBe(email);
    const me = await http(url('identity'), '/v1/me', { token: verify.json.session_token });
    expect(me.status).toBe(200);
    expect(me.json.account.email).toBe(email);
    // a link works once
    const again = await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
    expect(again.status).toBeGreaterThanOrEqual(400);
    expect(errorOf(again).code).toBe('identity.magic_link_invalid');
    // no session, no account
    expect((await http(url('identity'), '/v1/me')).status).toBe(401);
    acct = { email, session: verify.json.session_token, testKey: '', liveKey: '' };
  });

  // 2 ------------------------------------------------------------------------------------------
  step('2. create a test key and a live key', ['identity'], async () => {
    for (const mode of ['test', 'live'] as const) {
      const r = await http(url('identity'), '/v1/keys', { token: acct.session, body: { name: `e2e ${mode}`, mode } });
      expect(r.status).toBe(201);
      expect(r.json.secret.startsWith(`fnchain_${mode}_`)).toBe(true);
      expect(r.json.key.mode).toBe(mode);
      expect(r.json.key.prefix.length).toBeGreaterThan(4);
      if (mode === 'test') acct.testKey = r.json.secret;
      else acct.liveKey = r.json.secret;
    }
    const list = await http(url('identity'), '/v1/keys', { token: acct.session });
    expect(list.json.keys.length).toBe(2);
    expect(JSON.stringify(list.json)).not.toContain(acct.liveKey);
  });

  // 3 ------------------------------------------------------------------------------------------
  step('3. list plans and quote', ['identity', 'billing'], async () => {
    const p = await http(url('billing'), '/v1/pricing');
    expect(p.status).toBe(200);
    expect(p.json.plans.map((x: any) => x.id)).toEqual(['lite', 'pro', 'max']);
    for (const cfg of plans.plans) {
      const plan = p.json.plans.find((x: any) => x.id === cfg.id);
      expect(plan.credits_month).toBe(String(cfg.credits_month));
      expect(plan.price.month_usd_cents).toBe(cfg.price_usd_month * 100);
    }
    const q = await http(url('billing'), '/v1/billing/quote', { token: acct.session, body: { plan_id: 'pro', billing: 'month' } });
    expect(q.status).toBe(200);
    const pro = plans.plans.find((x: any) => x.id === 'pro');
    expect(q.json.list_usd_cents).toBe(pro.price_usd_month * 100);
    expect(q.json.total_usd_cents).toBeLessThanOrEqual(q.json.list_usd_cents);
    expect(q.json.credits_month).toBe(String(pro.credits_month));
    const year = await http(url('billing'), '/v1/billing/quote', { token: acct.session, body: { plan_id: 'pro', billing: 'year' } });
    expect(year.json.total_usd_cents).toBeLessThan(year.json.list_usd_cents);
    const bad = await http(url('billing'), '/v1/billing/quote', { token: acct.session, body: { plan_id: 'enterprise', billing: 'month' } });
    expect(bad.status).toBe(400);
  });

  // 4 ------------------------------------------------------------------------------------------
  step('4. dev checkout for a plan, webhook, credits visible', ['identity', 'billing'], async () => {
    const before = await balance(acct);
    expect(before.balance.total).toBe(0);
    const co = await http(url('billing'), '/v1/billing/checkout', { token: acct.session, body: { plan_id: 'pro', billing: 'month' } });
    expect(co.status).toBe(200);
    expect(co.json.order_id).toMatch(/^ord_/);
    await payDevOrder(co.json.checkout_url);
    const after = await balance(acct);
    const pro = plans.plans.find((x: any) => x.id === 'pro');
    expect(after.subscription.plan_id).toBe('pro');
    expect(after.subscription.status).toBe('active');
    expect(after.balance.monthly).toBe(mc(pro.credits_month));
    expect(after.balance.total).toBeGreaterThanOrEqual(mc(pro.credits_month));
    const orders = await http(url('billing'), '/v1/billing/orders', { token: acct.session });
    expect(orders.json.orders.find((o: any) => o.id === co.json.order_id).status).toBe('paid');
    // the same webhook twice does not grant twice
    await payDevOrder(co.json.checkout_url).catch(() => undefined);
    expect((await balance(acct)).balance.monthly).toBe(mc(pro.credits_month));
  });

  // 5 ------------------------------------------------------------------------------------------
  step('5. EVM call through the gateway: output and headers', ['identity', 'billing', 'gateway', 'evm'], async () => {
    creditsBefore = (await balance(acct)).balance.total;
    const r = await callApi(acct.liveKey, { tx: TX });
    okCalls += 1;
    expect(r.status, r.text).toBe(200);
    expect(r.json.transaction.from).toBe(SENDER);
    expect(r.json.call.function).toBe('transfer');
    expect(r.json.call.args[1].value).toBe('1000');
    expect(r.headers.get('x-api-version')).toBe('evm.tx.decode@1.0.0');
    expect(r.headers.get('x-credits-used')).toBe('0.001');
    expect(r.headers.get('x-credits-used')).toBe(credits(INSTANT));
    expect(r.headers.get('x-credits-remaining')).toBe(credits(creditsBefore - INSTANT));
    feedbackUrl = r.headers.get('x-feedback-url') ?? '';
    expect(feedbackUrl).toContain('/v1/feedback/');
    okRequestId = r.headers.get('x-request-id') ?? '';
    expect(okRequestId).toMatch(/^req_/);
    expect((await balance(acct)).balance.total).toBe(creditsBefore - INSTANT);
  });

  // 6 ------------------------------------------------------------------------------------------
  step('6. a failing call costs 0 credits', ['identity', 'billing', 'gateway', 'evm'], async () => {
    const before = (await balance(acct)).balance.total;
    const r = await callApi(acct.liveKey, { tx: '0xzz' });
    failedCalls += 1;
    expect(r.status).toBe(400);
    expect(errorOf(r).code).toBe('evm.invalid_hex');
    expect(errorOf(r).feedback_url).toContain('/v1/feedback/');
    expect(r.headers.get('x-credits-used')).toBe('0');
    expect(r.headers.get('x-credits-remaining')).toBe(credits(before));
    expect((await balance(acct)).balance.total).toBe(before);
    const malformed = await callApi(acct.liveKey, { nope: true });
    failedCalls += 1;
    expect(errorOf(malformed).code).toBe('invalid_input');
    expect((await balance(acct)).balance.total).toBe(before);
    const noKey = await http(url('gateway'), '/v1/evm/tx/decode', { body: { tx: TX } });
    expect(noKey.status).toBe(401);
    expect(errorOf(noKey).code).toBe('missing_key');
  });

  // 7 ------------------------------------------------------------------------------------------
  step('7. Fnchain-Version pins a version; an unknown one is api_version_not_found', ['identity', 'billing', 'gateway', 'evm'], async () => {
    const pinned = await callApi(acct.liveKey, { tx: TX }, { 'Fnchain-Version': '1' });
    okCalls += 1;
    expect(pinned.status).toBe(200);
    expect(pinned.headers.get('x-api-version')).toBe('evm.tx.decode@1.0.0');
    const full = await callApi(acct.liveKey, { tx: TX }, { 'Fnchain-Version': '1.0.0' });
    okCalls += 1;
    expect(full.status).toBe(200);
    const before = (await balance(acct)).balance.total;
    const missing = await callApi(acct.liveKey, { tx: TX }, { 'Fnchain-Version': '9' });
    failedCalls += 1;
    expect(missing.status).toBe(404);
    expect(errorOf(missing).code).toBe('api_version_not_found');
    expect(missing.headers.get('x-credits-used')).toBe('0');
    expect((await balance(acct)).balance.total).toBe(before);
    const junk = await callApi(acct.liveKey, { tx: TX }, { 'Fnchain-Version': 'latest' });
    failedCalls += 1;
    expect(errorOf(junk).code).toBe('invalid_version');
  });

  // 8 ------------------------------------------------------------------------------------------
  step('8. feedback once per call; the second post fails', ['identity', 'billing', 'gateway', 'evm', 'feedback'], async () => {
    const path = new URL(feedbackUrl).pathname;
    const first = await http(url('gateway'), path, { body: { kind: 'wrong_result', message: 'e2e: the decoded value looks off', expected: 'e2e expected text' } });
    expect(first.status, first.text).toBe(201);
    expect(first.json.id).toBeTruthy();
    const second = await http(url('gateway'), path, { body: { kind: 'idea', message: 'e2e: again' } });
    expect(second.status).toBe(409);
    expect(errorOf(second).code).toBe('feedback.already_submitted');
    const list = await http(url('feedback'), '/v1/feedback', { token: acct.session });
    expect(list.status).toBe(200);
    expect(list.json.reports.some((x: any) => x.id === first.json.id)).toBe(true);
    // a report that holds a key is refused (ADR-006)
    const other = await callApi(acct.liveKey, { tx: TX });
    okCalls += 1;
    const leak = await http(url('gateway'), new URL(other.headers.get('x-feedback-url') ?? '').pathname, { body: { kind: 'bug', message: `my key is ${acct.liveKey}` } });
    expect(leak.status).toBe(400);
    expect(errorOf(leak).code).toBe('feedback.secret_detected');
    const garbage = await http(url('gateway'), '/v1/feedback/fb.not-a-token', { body: { kind: 'bug', message: 'x' } });
    expect(garbage.status).toBeGreaterThanOrEqual(400);
  });

  // 9 ------------------------------------------------------------------------------------------
  step('9. run a draw and check its effect', ['identity', 'billing'], async () => {
    const before = await balance(acct);
    const pulls = before.draws.pulls_available;
    expect(pulls).toBeGreaterThanOrEqual(plans.plans.find((x: any) => x.id === 'pro').gacha_pulls_month);
    const r = await http(url('billing'), '/v1/draws/pull', { token: acct.session, body: { count: 1 } });
    expect(r.status, r.text).toBe(200);
    expect(r.json.pulls.length).toBe(1);
    const pull = r.json.pulls[0];
    const reward = gacha.rewards.find((x: any) => x.id === pull.reward.id);
    expect(reward, `unknown reward ${pull.reward.id}`).toBeTruthy();
    expect(reward.rarity).toBe(pull.rarity);
    expect(r.json.draws.pulls_available).toBe(pulls - 1);
    expect(pull.pity_after).toBe(pull.rarity === 'legendary' ? 0 : pull.pity_before + 1);
    const after = await balance(acct);
    const e = reward.effect;
    if (e.type === 'credits_flat') expect(after.balance.total - before.balance.total).toBe(mc(e.value));
    if (e.type === 'credits_pct') expect(after.balance.total).toBeGreaterThan(before.balance.total);
    if (e.type === 'benefit_slot') expect(after.benefits.slots).toBe(before.benefits.slots + e.value);
    if (e.type === 'benefit_trial') expect(after.benefits.trials.some((t: any) => t.benefit === e.benefit)).toBe(true);
    if (e.type === 'free_calls') expect(after.free_calls.length).toBeGreaterThan(before.free_calls.length);
    const history = await http(url('billing'), '/v1/draws/history', { token: acct.session });
    expect(history.json.pulls[0].id).toBe(pull.id);
    // the server rolls: asking for more pulls than are left is refused
    const tooMany = await http(url('billing'), '/v1/draws/pull', { token: acct.session, body: { count: 1000 } });
    expect(tooMany.status).toBeGreaterThanOrEqual(400);
    expect(errorOf(tooMany).code).toBe('no_pulls_left');
  });

  // 10 -----------------------------------------------------------------------------------------
  step('10. buy a top-up', ['identity', 'billing'], async () => {
    const before = await balance(acct);
    const whole = plans.topup.suggested_credits as number;
    const t = await http(url('billing'), '/v1/billing/topup', { token: acct.session, body: { credits: whole } });
    expect(t.status, t.text).toBe(200);
    expect(Number.isInteger(t.json.amount_usd_cents)).toBe(true);
    expect(t.json.amount_usd_cents).toBeGreaterThan(0);
    await payDevOrder(t.json.checkout_url);
    const after = await balance(acct);
    expect(after.balance.prepaid - before.balance.prepaid).toBe(mc(whole));
    expect(after.balance.total - before.balance.total).toBe(mc(whole));
    expect(t.json.amount_usd_cents).toBe((whole * plans.topup.usd_cents_per_thousand_credits) / 1000);
  });

  // 11 -----------------------------------------------------------------------------------------
  step('11. no credits gives insufficient_credits with pay_url, and costs nothing', ['identity', 'billing', 'gateway', 'evm'], async () => {
    // A new account has no plan, so its live balance is empty. Test keys start with a grant of
    // `test_mode.credits_month` (100 credits, 100,000 instant calls): draining that over HTTP at 10 requests a second is too slow.
    const fresh = await newAccount();
    const r = await callApi(fresh.liveKey, { tx: TX });
    expect(r.status).toBe(402);
    expect(errorOf(r).code).toBe('insufficient_credits');
    expect(errorOf(r).pay_url).toMatch(/^https?:\/\/.+\/pay\//);
    expect(r.headers.get('x-credits-used')).toBe('0');
    const link = await http(url('billing'), `/v1/pay/${new URL(errorOf(r).pay_url).pathname.split('/').pop()}`);
    expect(link.status).toBe(200);
    expect(link.json.account_email_hint).toMatch(/\*\*\*/);
    expect((await balance(fresh)).balance.total).toBe(0);
    // the test key has its own balance and still works
    const test = await callApi(fresh.testKey, { tx: TX });
    expect(test.status, test.text).toBe(200);
    expect(test.headers.get('x-credits-remaining')).toBe(credits(mc(plans.test_mode.credits_month) - INSTANT));
    const tb = await balance(fresh);
    expect(tb.test_balance.total).toBe(mc(plans.test_mode.credits_month) - INSTANT);
  });

  // 12 -----------------------------------------------------------------------------------------
  step('12. usage read API shows the calls after the indexer runs', ['identity', 'billing', 'gateway', 'evm', 'usage'], async () => {
    const expectedCalls = okCalls + failedCalls;
    let usage: any;
    const deadline = Date.now() + 120_000;
    while (Date.now() < deadline) {
      usage = (await http(url('usage'), '/v1/usage?days=1&mode=live', { token: acct.session })).json;
      if (usage?.totals?.calls >= expectedCalls) break;
      await new Promise((r) => setTimeout(r, 3000));
    }
    expect(usage.totals.calls).toBe(expectedCalls);
    expect(usage.totals.failed).toBe(failedCalls);
    expect(mc(usage.totals.credits)).toBe(okCalls * INSTANT);
    const api = usage.by_api.find((x: any) => x.api_id === 'evm.tx.decode');
    expect(api.calls).toBe(expectedCalls);
    expect(usage.by_key.length).toBe(1);
    const calls = await http(url('usage'), '/v1/usage/calls?limit=50&mode=live', { token: acct.session });
    const mine = calls.json.calls.find((c: any) => c.request_id === okRequestId);
    expect(mine.api_id).toBe('evm.tx.decode');
    expect(mine.status).toBe(200);
    expect(mc(mine.credits)).toBe(INSTANT);
    // test traffic is a different ledger
    const testUsage = await http(url('usage'), '/v1/usage?days=1&mode=test', { token: acct.session });
    expect(testUsage.json.totals.calls).toBe(0);
    expect((await http(url('usage'), '/v1/usage?days=1&mode=live')).status).toBe(401);
  }, 180_000);

  // 13 -----------------------------------------------------------------------------------------
  step('13. MCP: tools/list returns 4 tools, then invoke_resource_action on an EVM API', ['identity', 'billing', 'gateway', 'evm', 'mcp'], async () => {
    const rpc = async (method: string, params: unknown, id: number) => {
      const res = await fetch(`${url('mcp')}/mcp`, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', Accept: 'application/json, text/event-stream', Authorization: `Bearer ${acct.liveKey}` },
        body: JSON.stringify({ jsonrpc: '2.0', id, method, params }),
      });
      const text = await res.text();
      const body = res.headers.get('content-type')?.includes('event-stream')
        ? text.split('\n').filter((l) => l.startsWith('data:')).map((l) => l.slice(5).trim()).pop() ?? '{}'
        : text;
      return { status: res.status, json: JSON.parse(body) };
    };
    const init = await rpc('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'e2e', version: '1' } }, 1);
    expect(init.status).toBe(200);
    const list = await rpc('tools/list', {}, 2);
    expect(list.json.result.tools.map((t: any) => t.name)).toEqual(['list_resources', 'list_resource_actions', 'get_resource_action_schema', 'invoke_resource_action']);
    const before = (await balance(acct)).balance.total;
    const call = await rpc('tools/call', { name: 'invoke_resource_action', arguments: { resource: 'evm.tx', action: 'decode', payload: { tx: TX } } }, 3);
    expect(call.json.result.isError ?? false).toBe(false);
    expect(call.json.result.structuredContent.call.function).toBe('transfer');
    expect(call.json.result._meta.feedback_url).toContain('/v1/feedback/');
    expect((await balance(acct)).balance.total).toBe(before - INSTANT);
    // a failing invoke is an MCP error result and is free
    const bad = await rpc('tools/call', { name: 'invoke_resource_action', arguments: { resource: 'evm.tx', action: 'decode', payload: { tx: '0xzz' } } }, 4);
    expect(bad.json.result.isError).toBe(true);
    expect(bad.json.result.structuredContent.code).toBe('evm.invalid_hex');
    expect((await balance(acct)).balance.total).toBe(before - INSTANT);
    // no key, no tools
    const anon = await fetch(`${url('mcp')}/mcp`, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 5, method: 'tools/list' }) });
    expect(anon.status).toBe(401);
  });
});
