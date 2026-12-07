/**
 * Payment e2e on the Polar sandbox when Polar cannot reach the machine running the stack (a
 * container, a laptop behind NAT). The checkout is real: the app creates it, a headless browser
 * pays it with test card 4242. The webhook is the only thing played by hand: the test reads the
 * order or subscription back from the sandbox API and delivers the event Polar would send, signed
 * with the dev webhook secret (Standard Webhooks).
 *
 *   SNAPFZZ_POLAR_SANDBOX_API_KEY=... SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET=<any dev secret> \
 *     bun scripts/dev.ts --detach --no-web --polar-sandbox
 *   SNAPFZZ_PAYMENTS_REPLAY=1 SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET=<same> bun test tests/e2e-payments/webhook-replay
 *
 * Sandbox only. Production never sees this key, secret or base URL.
 */
import { describe, expect, test } from 'bun:test';
import { type Account, billing, deliver, http, mc, newAccount, pricing, until, url } from './support';
import { payCheckout, polarApi } from './polar';

const ON = process.env.SNAPFZZ_PAYMENTS_REPLAY === '1';
const SECRET = process.env.SNAPFZZ_POLAR_SANDBOX_WEBHOOK_SECRET ?? '';
const plans = pricing('plans.json').plans as { id: string; credits_month: number }[];
const credits = (id: string) => mc(plans.find((p) => p.id === id)?.credits_month ?? 0);
const TOPUP = 1_000;
const TX = '0x02f8b001078459682f008506fc23ac0082fde894a0b86991c6218b36c1d19d4a2e9eb0ce3606eb4880b844a9059cbb000000000000000000000000000000000000000000000000000000000000dead00000000000000000000000000000000000000000000000000000000000003e8c080a0494b0c0692c06f6b5cf7110f6b0dbe9b9c92677b9b47dc1bf5dd84df5b5713c5a0594c74aba079c68cf42a60541fd3eac9992e0f0d66e051881968c7824353c43c';

type Order = { id: string; subscription_id: string | null; net_amount: number; product_id: string; refunded_amount: number; metadata: Record<string, string> };
const orderOf = async (checkoutId: string): Promise<Order> => {
  const r = await polarApi<{ items: Order[] }>(`/orders/?checkout_id=${checkoutId}`);
  if (!r.items[0]) throw new Error('the sandbox has no order for the checkout yet');
  return r.items[0];
};
/** The full sandbox order, once Polar has created it for a paid checkout. */
async function paidOrder(checkoutUrl: string): Promise<Order> {
  const paid = await payCheckout(checkoutUrl);
  return until('the sandbox order', async () => orderOf(paid.id).catch(() => undefined), 60_000);
}

const evidence: string[] = [];
const note = (s: string) => {
  evidence.push(s);
  console.log(`[payments] ${s}`);
};

describe.skipIf(!ON)('payments on the Polar sandbox, webhooks delivered by hand', () => {
  let a: Account;
  let proOrder: Order;
  let topupOrder: Order;
  let proPaidEvent = '';

  const checkout = async (plan: string, billingPeriod = 'month') => {
    const co = await http(url('billing'), '/v1/billing/checkout', { token: a.session, body: { plan_id: plan, billing: billingPeriod } });
    expect(co.status, co.text).toBe(200);
    expect(new URL(co.json.checkout_url).host).toBe('sandbox.polar.sh');
    return co.json as { checkout_url: string; order_id: string };
  };

  test('a delivery with a bad signature or a tampered body is refused', async () => {
    const r = await deliver(SECRET, 'order.paid', { id: 'x' }, { tamper: true });
    expect(r.status).toBe(401);
    const wrong = await deliver('not-the-secret', 'order.paid', { id: 'x' });
    expect(wrong.status).toBe(401);
  });

  test('1. PRO monthly: real checkout, paid with 4242, order.paid grants the plan once', async () => {
    a = await newAccount();
    expect((await billing(a)).balance.total).toBe(0);
    const co = await checkout('pro');
    proOrder = await paidOrder(co.checkout_url);
    expect(proOrder.metadata.order_id).toBe(co.order_id);
    const sent = await deliver(SECRET, 'order.paid', proOrder);
    expect(sent.status, sent.text).toBe(200);
    proPaidEvent = sent.id;
    const b = await billing(a);
    expect(b.subscription.plan_id).toBe('pro');
    expect(b.subscription.status).toBe('active');
    expect(b.balance.monthly).toBe(credits('pro'));
    note(`PRO order ${proOrder.id}: credits 0 -> ${b.balance.monthly / 1000}`);
    // The same delivery again, and the same order under a new delivery id: nothing more is granted.
    const same = await deliver(SECRET, 'order.paid', proOrder, { id: proPaidEvent });
    expect(same.json).toEqual({ duplicate: true });
    const again = await deliver(SECRET, 'order.paid', proOrder);
    expect(again.status).toBe(200);
    expect((await billing(a)).balance.monthly).toBe(credits('pro'));
    note(`replay of ${proPaidEvent} and the same order under a new event id: credits stay ${credits('pro') / 1000}`);
  }, 300_000);

  test('2. top-up of 1,000 credits grants prepaid credits once', async () => {
    const before = (await billing(a)).balance;
    const t = await http(url('billing'), '/v1/billing/topup', { token: a.session, body: { credits: TOPUP } });
    expect(t.status, t.text).toBe(200);
    topupOrder = await paidOrder(t.json.checkout_url);
    const sent = await deliver(SECRET, 'order.paid', topupOrder);
    expect(sent.status, sent.text).toBe(200);
    const after = (await billing(a)).balance;
    expect(after.prepaid).toBe(before.prepaid + mc(TOPUP));
    await deliver(SECRET, 'order.paid', topupOrder);
    expect((await billing(a)).balance.prepaid).toBe(after.prepaid);
    note(`top-up order ${topupOrder.id}: prepaid ${before.prepaid / 1000} -> ${after.prepaid / 1000}, replay changes nothing`);
  }, 300_000);

  test('3. a payment that does not match the order is refused and grants nothing', async () => {
    const t = await http(url('billing'), '/v1/billing/topup', { token: a.session, body: { credits: TOPUP } });
    const pending = t.json.order_id as string;
    const before = (await billing(a)).balance.prepaid;
    // The real, paid top-up order pointed at another pending order: checkout, id and product differ.
    const wrongOrder = await deliver(SECRET, 'order.paid', { ...topupOrder, id: 'ord-sandbox-other', metadata: { ...topupOrder.metadata, order_id: pending } });
    expect(wrongOrder.json.granted, wrongOrder.text).toBe(false);
    // The right order and checkout, but the amount is short.
    const short = await deliver(SECRET, 'order.paid', { ...topupOrder, id: 'ord-sandbox-short', net_amount: 1, total_amount: 1, metadata: { ...topupOrder.metadata, order_id: pending } });
    expect(short.json.granted, short.text).toBe(false);
    // Paid for another account's order.
    const other = await deliver(SECRET, 'order.paid', { ...topupOrder, id: 'ord-sandbox-acct', metadata: { ...topupOrder.metadata, account_id: 'acc_someoneelse' } });
    expect(other.json.granted ?? false, other.text).toBe(false);
    expect((await billing(a)).balance.prepaid).toBe(before);
    note(`mismatched order, short amount and foreign account: refused (${wrongOrder.json.payment_mismatch}, ${short.json.payment_mismatch}), prepaid stays ${before / 1000}`);
  });

  test('4. upgrade PRO to MAX, then downgrade to LITE', async () => {
    const co = await checkout('max');
    const max = await paidOrder(co.checkout_url);
    const sent = await deliver(SECRET, 'order.paid', max);
    expect(sent.status, sent.text).toBe(200);
    let b = await billing(a);
    expect(b.subscription.plan_id).toBe('max');
    note(`upgrade to MAX, order ${max.id}: monthly ${b.balance.monthly / 1000} (PRO was ${credits('pro') / 1000})`);
    // Polar keeps one subscription: the old one is cancelled when the new one is paid.
    const oldSub = await polarApi<{ status: string; cancel_at_period_end: boolean }>(`/subscriptions/${proOrder.subscription_id}`);
    expect(oldSub.status === 'canceled' || oldSub.cancel_at_period_end, JSON.stringify(oldSub)).toBe(true);
    const lite = await checkout('lite');
    const liteOrder = await paidOrder(lite.checkout_url);
    expect((await deliver(SECRET, 'order.paid', liteOrder)).status).toBe(200);
    b = await billing(a);
    expect(b.subscription.plan_id).toBe('lite');
    note(`downgrade to LITE, order ${liteOrder.id}: monthly ${b.balance.monthly / 1000}`);
    proOrder = liteOrder;
  }, 600_000);

  test('5. renewal: a subscription_cycle payment renews the credits; a short renewal is refused', async () => {
    const subId = proOrder.subscription_id as string;
    // Spend a little first, so the renewal visibly puts the monthly credits back to the plan's amount.
    const spent = await http(url('gateway'), '/v1/evm/tx/decode', { token: a.key, body: { tx: TX } });
    expect(spent.status, spent.text).toBe(200);
    const before = await until('the spend', async () => {
      const b = (await billing(a)).balance;
      return b.monthly < credits('lite') ? b : undefined;
    });
    const cycle = { ...proOrder, id: `renewal-${Date.now()}`, billing_reason: 'subscription_cycle', checkout_id: null, metadata: {} };
    const short = await deliver(SECRET, 'order.paid', { ...cycle, id: `${cycle.id}-short`, net_amount: 100, total_amount: 100 });
    expect(short.json.granted ?? false, short.text).toBe(false);
    const ok = await deliver(SECRET, 'order.paid', cycle);
    expect(ok.status, ok.text).toBe(200);
    const after = (await billing(a)).balance;
    note(`renewal of subscription ${subId}: monthly ${before.monthly / 1000} -> ${after.monthly / 1000}, short renewal refused`);
    expect(after.monthly).toBe(credits('lite'));
    expect(after.monthly).toBeGreaterThan(before.monthly);
    const replay = await deliver(SECRET, 'order.paid', cycle);
    expect((await billing(a)).balance.monthly).toBe(after.monthly);
    expect(replay.status).toBe(200);
  }, 120_000);

  test('6. cancel: Polar cancels at period end and the subscription.canceled event is applied', async () => {
    const r = await http(url('billing'), '/v1/billing/cancel', { token: a.session, body: {} });
    expect(r.status, r.text).toBe(200);
    const sub = await polarApi<any>(`/subscriptions/${proOrder.subscription_id}`);
    expect(sub.cancel_at_period_end).toBe(true);
    const sent = await deliver(SECRET, 'subscription.canceled', sub);
    expect(sent.status, sent.text).toBe(200);
    const b = await until('cancel flag', async () => {
      const s = await billing(a);
      return s.subscription?.cancel_at_period_end ? s : undefined;
    });
    expect(b.subscription.status).toBe('active');
    note(`cancel: Polar subscription ${sub.id} cancel_at_period_end=true, plan stays active until the period ends`);
  }, 120_000);

  test('7. refund claw-back: a refunded top-up takes its prepaid credits back, a full plan refund ends the plan', async () => {
    const before = (await billing(a)).balance;
    await polarApi('/refunds/', {
      method: 'POST',
      body: JSON.stringify({ order_id: topupOrder.id, reason: 'customer_request', amount: topupOrder.net_amount, comment: 'e2e claw-back' }),
    });
    const refunded = await until('the refunded order', async () => {
      const o = await polarApi<Order>(`/orders/${topupOrder.id}`);
      return o.refunded_amount > 0 ? o : undefined;
    });
    const sent = await deliver(SECRET, 'order.refunded', refunded);
    expect(sent.status, sent.text).toBe(200);
    const after = (await billing(a)).balance;
    expect(after.prepaid).toBeLessThan(before.prepaid);
    note(`refund of top-up ${topupOrder.id} (${refunded.refunded_amount} cents): prepaid ${before.prepaid / 1000} -> ${after.prepaid / 1000}`);
    const again = await deliver(SECRET, 'order.refunded', refunded);
    expect((await billing(a)).balance.prepaid).toBe(after.prepaid);
    expect(again.status).toBe(200);
    // The plan payment, refunded in full, ends the plan.
    await polarApi('/refunds/', {
      method: 'POST',
      body: JSON.stringify({ order_id: proOrder.id, reason: 'customer_request', amount: proOrder.net_amount, comment: 'e2e plan refund' }),
    });
    const plan = await until('the refunded plan order', async () => {
      const o = await polarApi<Order>(`/orders/${proOrder.id}`);
      return o.refunded_amount > 0 ? o : undefined;
    });
    expect((await deliver(SECRET, 'order.refunded', plan)).status).toBe(200);
    const b = await billing(a);
    note(`full refund of plan order ${proOrder.id}: subscription ${b.subscription?.status}, monthly ${b.balance.monthly / 1000}`);
    expect(b.subscription?.status === 'canceled' || b.balance.monthly === 0).toBe(true);
  }, 240_000);
});
