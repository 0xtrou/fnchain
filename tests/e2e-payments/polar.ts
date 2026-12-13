/**
 * Polar sandbox helpers for the payment e2e test: pay a hosted checkout with Stripe's test
 * card, and read a checkout's amounts. Sandbox only: the token is FNCHAIN_POLAR_SANDBOX_API_KEY.
 */
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright';

const API = 'https://sandbox-api.polar.sh/v1';

export async function polarApi<T>(path: string, init: RequestInit = {}): Promise<T> {
  const token = process.env.FNCHAIN_POLAR_SANDBOX_API_KEY;
  if (!token) throw new Error('FNCHAIN_POLAR_SANDBOX_API_KEY is not set');
  let res = await fetch(`${API}${path}`, { ...init, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' } });
  // The sandbox throttles refunds after a few runs: wait and try again.
  for (let attempt = 1; res.status === 429 && attempt <= 6; attempt++) {
    await Bun.sleep(10_000 * attempt);
    res = await fetch(`${API}${path}`, { ...init, headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' } });
  }
  const text = await res.text();
  if (!res.ok) throw new Error(`Polar ${path} → ${res.status}: ${text.slice(0, 300)}`);
  return JSON.parse(text) as T;
}

export type Checkout = { id: string; status: string; amount: number; discount_amount: number; total_amount: number; metadata: Record<string, string> };

/** The checkout behind a hosted checkout URL (`…/checkout/{client_secret}`). */
export async function checkoutOf(url: string): Promise<Checkout> {
  const secret = new URL(url).pathname.split('/').pop() ?? '';
  const res = await fetch(`${API}/checkouts/client/${secret}`);
  if (!res.ok) throw new Error(`checkout ${res.status}`);
  return (await res.json()) as Checkout;
}

/**
 * Pay a hosted checkout with test card 4242 (or the saved one) and a US address, and wait until
 * Polar marks it succeeded. `card` picks another Stripe test card, such as 4000000000000259, which
 * pays and then opens a dispute.
 */
export async function payCheckout(url: string, card = '4242424242424242'): Promise<Checkout> {
  const browser = await chromium.launch();
  try {
    const page = await browser.newPage({ viewport: { width: 1200, height: 1100 } });
    await page.goto(url, { waitUntil: 'domcontentloaded' });
    // A returning customer gets their saved card preselected and no card fields.
    await page.locator('iframe[title*="Secure payment input"]').first().waitFor({ timeout: 30_000 });
    const frame = page.frameLocator('iframe[title*="Secure payment input"]').first();
    const number = frame.locator('input[name="number"]');
    const saved = frame.getByText(card.slice(-4));
    await number.or(saved).first().waitFor({ timeout: 30_000 });
    if (await number.isVisible()) {
      await number.fill(card);
      await frame.locator('input[name="expiry"]').fill('12 / 34');
      await frame.locator('input[name="cvc"]').fill('123');
    }
    await page.fill('input[name="customer_name"]', 'E2E Tester');
    await page.selectOption('select[name="customer_billing_address.country"]', 'US');
    await page.fill('input[name="customer_billing_address.line1"]', '1 Test St', { timeout: 10_000 });
    await page.fill('input[name="customer_billing_address.city"]', 'San Francisco');
    await page.fill('input[name="customer_billing_address.postal_code"]', '94107');
    const state = page.locator('select[name="customer_billing_address.state"]');
    if (await state.count()) await state.selectOption('US-CA').catch(() => state.selectOption('CA'));
    // Stripe validates the card and address asynchronously; a press too early can stall the
    // submit, so wait, and press once more if the checkout is still open after 40 s.
    await page.waitForTimeout(1500);
    const first = await checkoutOf(url);
    for (let attempt = 0; attempt < 2; attempt++) {
      await page.click('button[type="submit"]', { timeout: 5000 }).catch(() => undefined);
      for (let i = 0; i < 20; i++) {
        await page.waitForTimeout(2000);
        const c = await polarApi<Checkout>(`/checkouts/${first.id}`);
        if (c.status === 'succeeded') return c;
        if (c.status === 'failed' || c.status === 'expired') throw new Error(`checkout ${c.status}`);
      }
    }
    throw new Error('checkout did not succeed after two presses');
  } catch (e) {
    const shot = join(tmpdir(), `fnchain-checkout-${Date.now()}.png`);
    await browser.contexts()[0]?.pages()[0]?.screenshot({ path: shot, fullPage: true }).catch(() => undefined);
    throw new Error(`${e instanceof Error ? e.message : String(e)} (screenshot: ${shot})`);
  } finally {
    await browser.close();
  }
}
