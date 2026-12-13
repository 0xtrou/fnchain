/**
 * Plan changes on the Polar sandbox (ADR-049): one subscription per customer, changed with Polar's
 * own subscription update. The first purchase is a real checkout paid with test card 4242; the
 * upgrade and downgrade are real sandbox updates, so the prorated orders are real. Webhooks are
 * delivered by hand, signed with the dev secret, from the objects read back from the sandbox API
 * (see webhook-replay.test.ts). Disputes are real too: Stripe's test card 4000000000000259 opens one.
 * The renewal is real with FNCHAIN_PAYMENTS_REAL_CYCLE=1 (the test moves the period end a minute
 * ahead and waits for Polar's scheduler, about 15 minutes); otherwise the cycle order is
 * synthesized from the subscription's last real order. A won dispute is always synthesized.
 *
 *   FNCHAIN_POLAR_SANDBOX_API_KEY=... FNCHAIN_POLAR_SANDBOX_WEBHOOK_SECRET=<any dev secret> \
 *     bun scripts/dev.ts --detach --no-web --polar-sandbox
 *   FNCHAIN_PAYMENTS_REPLAY=1 FNCHAIN_POLAR_SANDBOX_WEBHOOK_SECRET=<same> bun test tests/e2e-payments/plan-change
 */
import { describe, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { type Account, billing, deliver, http, mc, newAccount, pricing, ROOT, until, url } from './support';
import { payCheckout, polarApi } from './polar';

const ON = process.env.FNCHAIN_PAYMENTS_REPLAY === '1';
const SECRET = process.env.FNCHAIN_POLAR_SANDBOX_WEBHOOK_SECRET ?? '';
/** Wait for Polar to renew for real (about 15 minutes) instead of synthesizing the cycle order. */
const REAL_CYCLE = process.env.FNCHAIN_PAYMENTS_REAL_CYCLE === '1';
const ids: Record<string, string> = JSON.parse(readFileSync(join(ROOT, 'deploy/sandbox.local.json'), 'utf8'));
const plans = pricing('plans.json').plans as { id: string; credits_month: number; price_usd_month: number }[];
const credits = (id: string) => mc(plans.find((p) => p.id === id)?.credits_month ?? 0);

type Order = {
  id: string;
  created_at: string;
  billing_reason: string;
  subscription_id: string | null;
  net_amount: number;
  total_amount: number;
  product_id: string;
  refunded_amount: number;
  metadata: Record<string, string>;
  items?: { label: string; amount: number }[];
};
type Dispute = { id: string; order_id: string; status: string; amount: number; customer: { external_id: string | null } };
type Sub = { id: string; product_id: string; current_period_end: string; pending_update: { product_id: string | null; applies_at: string } | null; cancel_at_period_end: boolean };

const ordersOf = async (subId: string) => (await polarApi<{ items: Order[] }>(`/orders/?subscription_id=${subId}&limit=20`)).items;
/** The newest subscription_update order Polar made after `since`. */
const updateOrder = (subId: string, since: number) =>
  until('the prorated order', async () => (await ordersOf(subId)).find((o) => o.billing_reason === 'subscription_update' && Date.parse(o.created_at) >= since - 5000), 60_000);

const evidence: string[] = [];
const note = (s: string) => {
  evidence.push(s);
  console.log(`[plan-change] ${s}`);
};

describe.skipIf(!ON)('plan changes on the Polar sandbox', () => {
  let a: Account;
  let subId = '';
  let proUpgrade: Order;

  test('1. first purchase stays a checkout: LITE monthly, paid with 4242', async () => {
    a = await newAccount();
    const co = await http(url('billing'), '/v1/billing/checkout', { token: a.session, body: { plan_id: 'lite', billing: 'month' } });
    expect(co.status, co.text).toBe(200);
    const paid = await payCheckout(co.json.checkout_url);
    const order = await until('the sandbox order', async () => (await polarApi<{ items: Order[] }>(`/orders/?checkout_id=${paid.id}`)).items[0], 60_000);
    expect((await deliver(SECRET, 'order.paid', order)).status).toBe(200);
    subId = order.subscription_id as string;
    const b = await billing(a);
    expect(b.subscription.plan_id).toBe('lite');
    expect(b.balance.monthly).toBe(credits('lite'));
    note(`LITE order ${order.id}, subscription ${subId}: monthly ${b.balance.monthly / 1000}`);
    // A second checkout would be a second subscription: refused with the plan change hint.
    const again = await http(url('billing'), '/v1/billing/checkout', { token: a.session, body: { plan_id: 'pro', billing: 'month' } });
    expect(again.status).toBe(409);
    expect(again.json.error.code).toBe('billing.has_subscription');
  }, 300_000);

  test('2. upgrade LITE to PRO mid-period: quote, real prorated charge, extra credits once', async () => {
    const q = await http(url('billing'), '/v1/billing/plan-change/quote?plan_id=pro&billing=month', { token: a.session });
    expect(q.status, q.text).toBe(200);
    expect(q.json.direction).toBe('upgrade');
    // Minutes into the period: close to the whole difference, 14900 - 2900 cents.
    expect(Math.abs(q.json.charge_usd_cents - 12000)).toBeLessThanOrEqual(2);
    const before = (await billing(a)).balance;
    const since = Date.now();
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, body: { plan_id: 'pro', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    // The plan switches when Polar has charged; the credits wait for the webhook.
    expect(r.json.subscription.plan_id).toBe('pro');
    expect(r.json.plan_change.direction).toBe('upgrade');
    const sub = await polarApi<Sub>(`/subscriptions/${subId}`);
    expect(sub.product_id).toBe(ids.POLAR_PRODUCT_PRO_MONTH);
    proUpgrade = await updateOrder(subId, since);
    expect(Math.abs(proUpgrade.net_amount - q.json.charge_usd_cents)).toBeLessThanOrEqual(2);
    const sent = await deliver(SECRET, 'order.paid', proUpgrade);
    expect(sent.status, sent.text).toBe(200);
    expect(sent.json.order_id).toBeTruthy();
    const after = (await billing(a)).balance;
    const extra = after.monthly - before.monthly;
    expect(extra).toBeGreaterThan(credits('pro') - credits('lite') - 1000);
    expect(extra).toBeLessThanOrEqual(credits('pro') - credits('lite'));
    expect((await billing(a)).subscription.period_end).toBeTruthy();
    note(`upgrade order ${proUpgrade.id}: charged ${proUpgrade.net_amount} cents (quote ${q.json.charge_usd_cents}), monthly +${extra / 1000}`);
    // Replay: the same event id, then the same order under a new event id.
    const same = await deliver(SECRET, 'order.paid', proUpgrade, { id: sent.id });
    expect(same.json).toEqual({ duplicate: true });
    const again = await deliver(SECRET, 'order.paid', proUpgrade);
    expect(again.json.duplicate).toBe(true);
    expect((await billing(a)).balance.monthly).toBe(after.monthly);
    note(`replay of ${sent.id} and of order ${proUpgrade.id} under a new event id: nothing more granted`);
  }, 300_000);

  test('3. an upgrade whose charge is not the quote grants nothing', async () => {
    const before = (await billing(a)).balance.monthly;
    const since = Date.now();
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, body: { plan_id: 'max', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    const real = await updateOrder(subId, since);
    // The real order with 5 dollars less than Polar charged.
    const short = await deliver(SECRET, 'order.paid', { ...real, net_amount: real.net_amount - 500, total_amount: real.total_amount - 500 });
    expect(short.status, short.text).toBe(200);
    expect(short.json).toEqual({ payment_mismatch: 'amount', granted: false });
    expect((await billing(a)).balance.monthly).toBe(before);
    // The change waits for review: the genuine delivery afterwards grants nothing either.
    const genuine = await deliver(SECRET, 'order.paid', real);
    expect(genuine.json.granted ?? false).toBe(false);
    expect((await billing(a)).balance.monthly).toBe(before);
    expect((await billing(a)).subscription.plan_id).toBe('max');
    note(`upgrade to MAX, order ${real.id} (${real.net_amount} cents) delivered 500 cents short: plan_change_amount_mismatch, nothing granted`);
  }, 300_000);

  test('4. refund of a prorated order takes back its share of the extra credits', async () => {
    const before = (await billing(a)).balance.monthly;
    const half = Math.floor(proUpgrade.net_amount / 2);
    // A charge made off-session settles a little later; until then Polar has no payment to refund.
    await until('a refundable payment', async () =>
      polarApi('/refunds/', { method: 'POST', body: JSON.stringify({ order_id: proUpgrade.id, reason: 'customer_request', amount: half, comment: 'e2e partial refund of an upgrade' }) }).then(
        () => true,
        (e) => (String(e).includes('RefundPaymentTransactionNotFound') ? undefined : Promise.reject(e)),
      ),
    90_000);
    const partial = await until('the partial refund', async () => {
      const o = await polarApi<Order>(`/orders/${proUpgrade.id}`);
      return o.refunded_amount > 0 ? o : undefined;
    });
    const sent = await deliver(SECRET, 'order.refunded', partial);
    expect(sent.status, sent.text).toBe(200);
    const mid = (await billing(a)).balance.monthly;
    const granted = credits('pro') - credits('lite');
    expect(before - mid).toBeGreaterThan(granted / 2 - 1000);
    expect(before - mid).toBeLessThanOrEqual(granted / 2);
    // Replay of the same refund takes nothing more.
    await deliver(SECRET, 'order.refunded', partial);
    expect((await billing(a)).balance.monthly).toBe(mid);
    note(`partial refund ${half} cents of ${proUpgrade.id}: monthly ${before / 1000} -> ${mid / 1000}`);
    // The plan stays: Polar keeps the subscription on its product.
    expect((await billing(a)).subscription.plan_id).toBe('max');
  }, 120_000);

  test('5. downgrade MAX to LITE waits for the next cycle; the customer can cancel it', async () => {
    const q = await http(url('billing'), '/v1/billing/plan-change/quote?plan_id=lite&billing=month', { token: a.session });
    expect(q.json.direction).toBe('downgrade');
    expect(q.json.charge_usd_cents).toBe(0);
    const before = await billing(a);
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, body: { plan_id: 'lite', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    expect(r.json.subscription.plan_id).toBe('max');
    expect(r.json.scheduled_change.plan_id).toBe('lite');
    expect(mc(r.json.balance.monthly)).toBe(before.balance.monthly);
    const sub = await polarApi<Sub>(`/subscriptions/${subId}`);
    expect(sub.pending_update?.product_id).toBe(ids.POLAR_PRODUCT_LITE_MONTH);
    // `from` is to the second.
    expect(Math.abs(Date.parse(r.json.scheduled_change.from) - Date.parse(sub.pending_update?.applies_at ?? ''))).toBeLessThan(1000);
    // Polar's subscription.updated for the same state keeps it.
    expect((await deliver(SECRET, 'subscription.updated', sub)).json.scheduled_change).toBe('kept');
    note(`downgrade to LITE scheduled for ${sub.pending_update?.applies_at}; nothing charged`);
    const c = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, method: 'DELETE' });
    expect(c.status, c.text).toBe(200);
    expect(c.json.scheduled_change).toBeNull();
    const cleared = await polarApi<Sub>(`/subscriptions/${subId}`);
    expect(cleared.pending_update).toBeNull();
    const none = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, method: 'DELETE' });
    expect(none.json.error.code).toBe('billing.no_scheduled_change');
    note('scheduled downgrade cancelled: Polar pending_update cleared');
  }, 120_000);

  test('6. a scheduled downgrade applies at the cycle', async () => {
    const r = await http(url('billing'), '/v1/billing/plan-change', { token: a.session, body: { plan_id: 'lite', billing: 'month' } });
    expect(r.status, r.text).toBe(200);
    let cycle: Order;
    if (REAL_CYCLE) {
      // Move the renewal a minute ahead; Polar's scheduler renews within about 15 minutes, applying
      // the pending update (measured: MEM-053).
      await polarApi(`/subscriptions/${subId}`, { method: 'PATCH', body: JSON.stringify({ current_billing_period_end: new Date(Date.now() + 60_000).toISOString() }) });
      cycle = await until('the real cycle order', async () => (await ordersOf(subId)).find((o) => o.billing_reason === 'subscription_cycle'), 40 * 60_000);
      expect(cycle.product_id).toBe(ids.POLAR_PRODUCT_LITE_MONTH);
    } else {
      // The cycle order is the last real order of the subscription with what Polar puts on a
      // renewal after the pending update: the LITE product and price, reason subscription_cycle.
      const [last] = await ordersOf(subId);
      cycle = { ...last, id: `cycle-${Date.now()}`, billing_reason: 'subscription_cycle', product_id: ids.POLAR_PRODUCT_LITE_MONTH, net_amount: 2900, total_amount: 2900, checkout_id: null } as Order;
    }
    const sent = await deliver(SECRET, 'order.paid', cycle);
    expect(sent.status, sent.text).toBe(200);
    const b = await billing(a);
    expect(b.subscription.plan_id).toBe('lite');
    expect(b.balance.monthly).toBe(credits('lite'));
    expect(b.scheduled_change).toBeNull();
    // The cycle's subscription.updated (pending update gone, product LITE) finds nothing to do.
    const upd = await deliver(SECRET, 'subscription.updated', await polarApi<Sub>(`/subscriptions/${subId}`).catch(() => ({ id: subId, product_id: ids.POLAR_PRODUCT_LITE_MONTH, pending_update: null })));
    expect(upd.status).toBe(200);
    expect((await billing(a)).subscription.plan_id).toBe('lite');
    note(`cycle on the LITE product (${REAL_CYCLE ? 'real' : 'synthesized'} order ${cycle.id}, ${cycle.net_amount} cents): plan lite, monthly ${b.balance.monthly / 1000}`);
    if (!REAL_CYCLE) await polarApi(`/subscriptions/${subId}`, { method: 'PATCH', body: JSON.stringify({ pending_update: null }) });
  }, 45 * 60_000);

  test('7. a real sandbox dispute freezes the top-up credits; lost keeps them, won gives them back', async () => {
    // Stripe's test card 4000000000000259 pays and then opens a dispute, which Polar's sandbox
    // reports under /v1/disputes. A new account, so no saved 4242 card is preselected.
    const d = await newAccount();
    const disputed = async () => {
      const t = await http(url('billing'), '/v1/billing/topup', { token: d.session, body: { credits: 1000 } });
      expect(t.status, t.text).toBe(200);
      const paid = await payCheckout(t.json.checkout_url, '4000000000000259');
      const order = await until('the top-up order', async () => (await polarApi<{ items: Order[] }>(`/orders/?checkout_id=${paid.id}`)).items[0], 60_000);
      expect((await deliver(SECRET, 'order.paid', order)).status).toBe(200);
      const dispute = await until('the sandbox dispute', async () => (await polarApi<{ items: Dispute[] }>('/disputes/?limit=50')).items.find((x) => x.order_id === order.id), 180_000);
      return { order, dispute };
    };
    const first = await disputed();
    const base = (await billing(d)).balance.prepaid;
    expect(base).toBe(mc(1000));
    const open = await deliver(SECRET, 'dispute.created', first.dispute);
    expect(open.status, open.text).toBe(200);
    expect((await billing(d)).balance.prepaid).toBe(0);
    // A replay freezes nothing more.
    await deliver(SECRET, 'dispute.updated', first.dispute);
    expect((await billing(d)).balance.prepaid).toBe(0);
    note(`real dispute ${first.dispute.id} (${first.dispute.status}) on top-up ${first.order.id}: 1000 prepaid credits frozen`);
    // Accepting the dispute settles it as lost.
    await polarApi(`/disputes/${first.dispute.id}/accept`, { method: 'POST' });
    const lostDispute = await until('the lost dispute', async () => {
      const x = await polarApi<Dispute>(`/disputes/${first.dispute.id}`);
      return x.status === 'lost' ? x : undefined;
    }, 120_000);
    const lost = await deliver(SECRET, 'dispute.updated', lostDispute);
    expect(lost.json.status, lost.text).toBe('lost');
    expect((await billing(d)).balance.prepaid).toBe(0);
    // A refund event for the same order afterwards takes nothing twice.
    await deliver(SECRET, 'order.refunded', { ...first.order, refunded_amount: first.order.net_amount });
    expect((await billing(d)).balance.prepaid).toBe(0);
    note(`dispute ${first.dispute.id} accepted, status lost: credits stay taken, prepaid 0`);
    const second = await disputed();
    expect((await billing(d)).balance.prepaid).toBe(mc(1000));
    expect((await deliver(SECRET, 'dispute.created', second.dispute)).status).toBe(200);
    expect((await billing(d)).balance.prepaid).toBe(0);
    // The sandbox cannot win a dispute: the won event is the real dispute with status won.
    const won = await deliver(SECRET, 'dispute.updated', { ...second.dispute, status: 'won', resolved: true, closed: true });
    expect(won.json.released, won.text).toBe(mc(1000));
    expect((await billing(d)).balance.prepaid).toBe(mc(1000));
    await deliver(SECRET, 'dispute.updated', { ...second.dispute, status: 'won', resolved: true, closed: true });
    expect((await billing(d)).balance.prepaid).toBe(mc(1000));
    note(`real dispute ${second.dispute.id} on ${second.order.id}: frozen, then won (status synthesized): 1000 credits back, replay changes nothing`);
  }, 600_000);

  test('evidence', () => {
    console.log(`\n[plan-change] evidence:\n${evidence.map((e) => `  - ${e}`).join('\n')}`);
  });
});
