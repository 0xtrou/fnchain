/**
 * Polar setup for production billing (FR-BL-1). Usage:
 *   bun scripts/polar-setup.ts            create or update products, discounts and the webhook
 *   bun scripts/polar-setup.ts --check    only show what would change
 *   bun scripts/polar-setup.ts --sandbox  the same in the Polar sandbox, for the payment e2e test
 *
 * Needs FNCHAIN_POLAR_API_KEY (an organization access token for the Fnchain org), plus
 * CLOUDFLARE_API_TOKEN and CLOUDFLARE_ACCOUNT_ID to store the webhook secret on the billing Worker.
 *
 * Everything is built from packages/pricing, so prices are never typed twice (ADR-010):
 * - one recurring product per plan and period (POLAR_PRODUCT_{PLAN}_{MONTH|YEAR});
 * - one pay-what-you-want product for top-ups, whose amount the checkout sets (POLAR_PRODUCT_TOPUP);
 * - one discount per promotion offer (POLAR_DISCOUNT_{PROMOTION}_{MONTH|YEAR});
 * - one custom benefit per plan and one for top-ups, whose note thanks the customer in Polar's
 *   purchase email (words in scripts/polar-copy.ts).
 * Each object carries metadata.fnchain_key, so a second run finds and updates it instead of
 * creating another. The ids go into the deploy config (deploy/local.json, ADR-054) as billing Worker vars; they are not secrets.
 * The webhook signing secret goes straight to the Worker and is never printed or written to disk.
 *
 * --sandbox uses FNCHAIN_POLAR_SANDBOX_API_KEY against sandbox-api.polar.sh, writes the ids to
 * deploy/sandbox.local.json (gitignored) and creates no webhook endpoint: the e2e test receives sandbox events with
 * `polar webhook listen`, which forwards them to the local billing Worker.
 */
import { spawnSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { planDescription, planNote, THANKS_TITLE, topupDescription, topupNote, type CopyPlan } from './polar-copy';
import { configPath, readDeployConfig } from './deploy-config';

const ROOT = resolve(import.meta.dir, '..');
const SANDBOX = process.argv.includes('--sandbox');
const API = SANDBOX ? 'https://sandbox-api.polar.sh/v1' : 'https://api.polar.sh/v1';
const BILLING_WORKER = 'fnchain-billing-billing';
// Hosts come from the deploy config (ADR-054): the billing Worker's BILLING_ORIGIN and the web's FNCHAIN_SITE_ORIGIN.
type DeployCfg = { workers: { name: string; vars: Record<string, string> }[]; web: { vars: Record<string, string> } };
const deployCfg = readDeployConfig<DeployCfg>(configPath(), true);
const configured = (v: string | undefined, name: string): string => {
  if (!v || v.includes('YOUR_DOMAIN')) throw new Error(`${name} is not set in the deploy config (docs/self-host.md)`);
  return v;
};
const BILLING_ORIGIN = configured(deployCfg.workers.find((w) => w.name === BILLING_WORKER)?.vars.BILLING_ORIGIN, 'BILLING_ORIGIN');
const SITE_ORIGIN = configured(deployCfg.web.vars.FNCHAIN_SITE_ORIGIN, 'FNCHAIN_SITE_ORIGIN');
const PLATFORM_ORIGIN = configured(deployCfg.web.vars.FNCHAIN_WEB_ORIGIN, 'FNCHAIN_WEB_ORIGIN');
const WEBHOOK_URL = `${BILLING_ORIGIN}/v1/webhooks/polar`;
const WEBHOOK_EVENTS = [
  'order.paid',
  'subscription.active',
  'subscription.canceled',
  'subscription.uncanceled',
  'subscription.revoked',
  'order.refunded',
  'subscription.past_due',
  'subscription.updated',
  'dispute.created',
  'dispute.updated',
];
const CHECK = process.argv.includes('--check');
const TOKEN_ENV = SANDBOX ? 'FNCHAIN_POLAR_SANDBOX_API_KEY' : 'FNCHAIN_POLAR_API_KEY';
const TOKEN = process.env[TOKEN_ENV];
if (!TOKEN) throw new Error(`Set ${TOKEN_ENV}`);

const log = (m: string) => console.log(`[polar] ${m}`);
const readJson = (p: string) => JSON.parse(readFileSync(join(ROOT, p), 'utf8'));

interface Plan {
  id: string;
  name: string;
  price_usd_month: number;
  credits_month: number;
  benefit_slots: number;
  gacha_pulls_month: number;
}
interface Offer {
  billing: 'monthly' | 'yearly';
  percent_off: number;
  duration_months: number;
}
interface Promotion {
  id: string;
  name: string;
  starts_at: string;
  ends_at: string;
  plans: string[];
  offers: Offer[];
}

const plansCfg = readJson('packages/pricing/plans.json');
const plans: Plan[] = plansCfg.plans;
const annualPct: number = Math.round(plansCfg.annual.discount * 100);
const topup = plansCfg.topup as { min_credits: number; max_credits: number; suggested_credits: number; usd_cents_per_thousand_credits: number };
const promotions: Promotion[] = readJson('packages/pricing/promotions.json').promotions;

async function polar<T>(method: string, path: string, body?: unknown): Promise<T> {
  const res = await fetch(`${API}${path}`, {
    method,
    headers: { Authorization: `Bearer ${TOKEN}`, 'Content-Type': 'application/json', Accept: 'application/json' },
    body: body === undefined ? undefined : JSON.stringify(body),
  });
  const text = await res.text();
  if (!res.ok) throw new Error(`${method} ${path} → ${res.status}: ${text}`);
  return (text ? JSON.parse(text) : undefined) as T;
}

type Keyed = { id: string; name: string; metadata?: Record<string, unknown> };
async function listAll<T extends Keyed>(path: string): Promise<T[]> {
  const out: T[] = [];
  for (let page = 1; ; page++) {
    const sep = path.includes('?') ? '&' : '?';
    const r = await polar<{ items: T[]; pagination: { max_page: number } }>('GET', `${path}${sep}limit=100&page=${page}`);
    out.push(...r.items);
    if (page >= r.pagination.max_page) return out;
  }
}
const byKey = <T extends Keyed>(items: T[], key: string) => items.find((i) => i.metadata?.fnchain_key === key);

const envKey = (s: string) => s.toUpperCase().replace(/[^A-Z0-9]/g, '_');
const usd = (cents: number) => `$${(cents / 100).toFixed(2)}`;
// Config amounts are whole credits; one credit is USD 0.01 (ADR-029).
const grouped = (credits: number) => credits.toLocaleString('en-US');

// ---- Products ------------------------------------------------------------------------------

type Price = { amount_type: string; price_amount?: number; minimum_amount?: number; maximum_amount?: number; preset_amount?: number };
type Product = Keyed & { description?: string | null; recurring_interval: string | null; prices: (Price & { id: string; is_archived?: boolean })[]; is_archived: boolean };

interface WantProduct {
  key: string;
  envVar: string;
  name: string;
  description: string;
  interval: 'month' | 'year' | null;
  price: Price & { price_currency: 'usd' };
  /** fnchain_key of the thank-you benefit attached to the product. */
  thanks: string;
}

const copyPlan = (p: Plan): CopyPlan => ({ name: p.name, credits: grouped(p.credits_month), perks: p.benefit_slots, draws: p.gacha_pulls_month });

function wantedProducts(): WantProduct[] {
  const out: WantProduct[] = [];
  for (const p of plans) {
    const month = p.price_usd_month * 100;
    // Same arithmetic as quote_plan in packages/billing/core/src/quote.rs: list minus the annual percentage.
    const yearList = month * 12;
    const year = yearList - Math.floor((yearList * annualPct + 50) / 100);
    out.push({
      key: `plan.${p.id}.month`,
      envVar: `POLAR_PRODUCT_${envKey(p.id)}_MONTH`,
      name: `Fnchain ${p.name} · monthly`,
      description: planDescription(copyPlan(p), null),
      interval: 'month',
      price: { amount_type: 'fixed', price_amount: month, price_currency: 'usd' },
      thanks: `thanks.plan.${p.id}`,
    });
    out.push({
      key: `plan.${p.id}.year`,
      envVar: `POLAR_PRODUCT_${envKey(p.id)}_YEAR`,
      name: `Fnchain ${p.name} · yearly`,
      description: planDescription(copyPlan(p), { percentOff: annualPct }),
      interval: 'year',
      price: { amount_type: 'fixed', price_amount: year, price_currency: 'usd' },
      thanks: `thanks.plan.${p.id}`,
    });
  }
  const perK = topup.usd_cents_per_thousand_credits;
  out.push({
    key: 'topup',
    envVar: 'POLAR_PRODUCT_TOPUP',
    name: 'Fnchain credits',
    description: topupDescription(usd(perK)),
    interval: null,
    thanks: 'thanks.topup',
    price: {
      amount_type: 'custom',
      price_currency: 'usd',
      minimum_amount: (topup.min_credits * perK) / 1_000,
      maximum_amount: (topup.max_credits * perK) / 1_000,
      preset_amount: (topup.suggested_credits * perK) / 1_000,
    },
  });
  return out;
}

const samePrice = (have: Price, want: Price) =>
  have.amount_type === want.amount_type &&
  (['price_amount', 'minimum_amount', 'maximum_amount', 'preset_amount'] as const).every((k) => (have[k] ?? null) === (want[k] ?? null));

async function syncProducts(): Promise<Record<string, string>> {
  const have = await listAll<Product>('/products/?is_archived=false');
  const ids: Record<string, string> = {};
  for (const w of wantedProducts()) {
    const found = byKey(have, w.key);
    const label = `${w.envVar} (${w.name}, ${w.price.price_amount !== undefined ? usd(w.price.price_amount) : 'custom'})`;
    if (!found) {
      if (CHECK) {
        log(`would create ${label}`);
        continue;
      }
      const p = await polar<Product>('POST', '/products/', {
        name: w.name,
        description: w.description,
        recurring_interval: w.interval,
        prices: [w.price],
        metadata: { fnchain_key: w.key },
      });
      ids[w.envVar] = p.id;
      log(`created ${label} → ${p.id}`);
      continue;
    }
    ids[w.envVar] = found.id;
    if (found.recurring_interval !== w.interval) throw new Error(`${w.key}: interval changed; archive ${found.id} in Polar and run again`);
    const live = found.prices.filter((p) => !p.is_archived);
    const current = live.length === 1 && samePrice(live[0], w.price);
    // Descriptions name credit amounts (ADR-029), so a changed description is updated too; prices stay.
    if (current && found.name === w.name && (found.description ?? '') === w.description) {
      log(`ok ${label}`);
      continue;
    }
    if (CHECK) {
      log(`would update ${label}`);
      continue;
    }
    // Sending a price without an id replaces the old one; existing subscriptions keep their price.
    await polar('PATCH', `/products/${found.id}`, {
      name: w.name,
      description: w.description,
      prices: current ? live.map((p) => ({ id: p.id })) : [w.price],
    });
    log(`updated ${label}`);
  }
  return ids;
}

// ---- Thank-you benefits ----------------------------------------------------------------------

type Benefit = Keyed & { type: string; description: string; properties?: { note?: string | null } };

function wantedBenefits(): { key: string; note: string }[] {
  return [...plans.map((p) => ({ key: `thanks.plan.${p.id}`, note: planNote({ platform: PLATFORM_ORIGIN, site: SITE_ORIGIN }) })), { key: 'thanks.topup', note: topupNote({ platform: PLATFORM_ORIGIN, site: SITE_ORIGIN }) }];
}

/** Creates or updates each thank-you benefit, then makes sure every product carries its own. */
async function syncBenefits(productIds: Record<string, string>): Promise<void> {
  const have = await listAll<Benefit>('/benefits/?type=custom');
  const ids: Record<string, string> = {};
  for (const w of wantedBenefits()) {
    const found = byKey(have, w.key);
    const body = { type: 'custom', description: THANKS_TITLE, properties: { note: w.note } };
    if (found && found.description === THANKS_TITLE && (found.properties?.note ?? '') === w.note) {
      ids[w.key] = found.id;
      log(`ok benefit ${w.key}`);
      continue;
    }
    if (CHECK) {
      log(`${found ? 'would update' : 'would create'} benefit ${w.key}`);
      if (found) ids[w.key] = found.id;
      continue;
    }
    if (found) {
      await polar('PATCH', `/benefits/${found.id}`, body);
      ids[w.key] = found.id;
      log(`updated benefit ${w.key}`);
    } else {
      const b = await polar<Benefit>('POST', '/benefits/', { ...body, visibility: 'public', metadata: { fnchain_key: w.key } });
      ids[w.key] = b.id;
      log(`created benefit ${w.key} → ${b.id}`);
    }
  }
  for (const w of wantedProducts()) {
    const productId = productIds[w.envVar];
    const benefitId = ids[w.thanks];
    if (!productId || !benefitId) continue;
    const product = await polar<{ benefits: { id: string }[] }>('GET', `/products/${productId}`);
    const current = product.benefits.map((b) => b.id);
    if (current.includes(benefitId)) continue;
    if (CHECK) {
      log(`would attach ${w.thanks} to ${w.envVar}`);
      continue;
    }
    await polar('POST', `/products/${productId}/benefits`, { benefits: [...current, benefitId] });
    log(`attached ${w.thanks} to ${w.envVar}`);
  }
}

// ---- Discounts -----------------------------------------------------------------------------

type Discount = Keyed & { basis_points?: number; duration: string; duration_in_months?: number | null; starts_at: string | null; ends_at: string | null };

/**
 * Polar applies a discount to the product's own price, while promotions are a percentage of the
 * monthly list price (promotions.json). The yearly product is already annualPct off, so its discount
 * is the remainder: 1 - (1 - offer) / (1 - annual).
 */
function basisPoints(o: Offer): number {
  if (o.billing === 'monthly') return o.percent_off * 100;
  const bps = Math.round(10_000 * (1 - (100 - o.percent_off) / (100 - annualPct)));
  if (bps <= 0) throw new Error(`a yearly offer of ${o.percent_off}% is not more than the ${annualPct}% annual discount`);
  return bps;
}

async function syncDiscounts(productIds: Record<string, string>): Promise<Record<string, string>> {
  const have = await listAll<Discount>('/discounts/');
  const ids: Record<string, string> = {};
  for (const pr of promotions) {
    if (Date.parse(pr.ends_at) <= Date.now()) continue;
    for (const o of pr.offers) {
      const period = o.billing === 'monthly' ? 'MONTH' : 'YEAR';
      const envVar = `POLAR_DISCOUNT_${envKey(pr.id)}_${period}`;
      const key = `promo.${pr.id}.${o.billing}`;
      const products = pr.plans.map((p) => productIds[`POLAR_PRODUCT_${envKey(p)}_${period}`]).filter(Boolean);
      // Monthly offers last duration_months renewals; a yearly offer covers the one yearly payment.
      const body = {
        name: `${pr.name} · ${o.billing} ${o.percent_off}% off`,
        type: 'percentage',
        basis_points: basisPoints(o),
        duration: o.billing === 'monthly' ? 'repeating' : 'once',
        ...(o.billing === 'monthly' ? { duration_in_months: o.duration_months } : {}),
        starts_at: pr.starts_at,
        ends_at: pr.ends_at,
        products,
        metadata: { fnchain_key: key },
      };
      const found = byKey(have, key);
      const same =
        found &&
        found.basis_points === body.basis_points &&
        found.duration === body.duration &&
        (found.duration_in_months ?? null) === (body.duration_in_months ?? null) &&
        Date.parse(found.starts_at ?? '') === Date.parse(body.starts_at) &&
        Date.parse(found.ends_at ?? '') === Date.parse(body.ends_at);
      if (found && same) {
        ids[envVar] = found.id;
        log(`ok ${envVar}`);
        continue;
      }
      if (CHECK) {
        log(`${found ? 'would update' : 'would create'} ${envVar} (${body.basis_points / 100}% of the product price)`);
        if (found) ids[envVar] = found.id;
        continue;
      }
      if (found) {
        const { type: _type, ...patch } = body;
        await polar('PATCH', `/discounts/${found.id}`, patch);
        ids[envVar] = found.id;
        log(`updated ${envVar}`);
      } else {
        const d = await polar<Discount>('POST', '/discounts/', body);
        ids[envVar] = d.id;
        log(`created ${envVar} → ${d.id}`);
      }
    }
  }
  return ids;
}

// ---- Webhook -------------------------------------------------------------------------------

type Endpoint = { id: string; url: string; events: string[]; format: string; secret?: string };

function putWorkerSecret(name: string, value: string): void {
  const r = spawnSync('bunx', ['wrangler', 'secret', 'put', name, '--name', BILLING_WORKER], {
    cwd: ROOT,
    input: value,
    encoding: 'utf8',
    env: { ...process.env, WRANGLER_SEND_METRICS: 'false' },
  });
  if (r.status !== 0) throw new Error(`wrangler secret put ${name} failed:\n${r.stdout}${r.stderr}`);
}

async function syncWebhook(): Promise<void> {
  const have = (await polar<{ items: Endpoint[] }>('GET', '/webhooks/endpoints?limit=100')).items;
  const found = have.find((e) => e.url === WEBHOOK_URL);
  if (found) {
    const missing = WEBHOOK_EVENTS.filter((e) => !found.events.includes(e));
    if (missing.length === 0 && found.format === 'raw') return log(`ok webhook ${WEBHOOK_URL}`);
    if (CHECK) return log(`would update webhook events (${missing.join(', ')})`);
    await polar('PATCH', `/webhooks/endpoints/${found.id}`, { events: WEBHOOK_EVENTS, format: 'raw' });
    return log('updated webhook events');
  }
  if (CHECK) return log(`would create webhook ${WEBHOOK_URL} and set POLAR_WEBHOOK_SECRET on ${BILLING_WORKER}`);
  const e = await polar<Endpoint>('POST', '/webhooks/endpoints', { url: WEBHOOK_URL, format: 'raw', events: WEBHOOK_EVENTS });
  if (!e.secret) throw new Error(`webhook ${e.id} created but Polar returned no secret; rotate it in Polar and set POLAR_WEBHOOK_SECRET`);
  putWorkerSecret('POLAR_WEBHOOK_SECRET', e.secret);
  log(`created webhook ${e.id}; POLAR_WEBHOOK_SECRET set on ${BILLING_WORKER}`);
}

// ---- Main ----------------------------------------------------------------------------------

const org = (await polar<{ items: { id: string; name: string; slug: string; avatar_url: string | null }[] }>('GET', '/organizations/')).items;
if (org.length !== 1) throw new Error(`the token must belong to one organization (got ${org.map((o) => o.slug).join(', ')})`);
const ORG = process.env.FNCHAIN_POLAR_ORG;
if (!SANDBOX && ORG && org[0].slug !== ORG) throw new Error(`the token must belong to the ${ORG} organization (got ${org[0].slug})`);
log(`organization ${org[0].name}${SANDBOX ? ' (sandbox)' : ''}`);

/** The logo Polar shows at the top of its emails, on checkout and in the portal. */
const LOGO = `${SITE_ORIGIN}/brand/fnchain-512.png`;
if (org[0].avatar_url === LOGO) log('ok logo');
else if (CHECK) log('would set logo');
else {
  await polar('PATCH', `/organizations/${org[0].id}`, { avatar_url: LOGO });
  log('set logo');
}

/**
 * One subscription per customer (ADR-049). A plan change is Polar's own subscription update: billing
 * sends an explicit `proration_behavior` on every change (`invoice` for upgrades, `next_period` for
 * downgrades). The organization default only covers changes made elsewhere, such as Polar's customer
 * portal: `next_period`, so they wait for the renewal, whose order billing reads by product.
 * More than one subscription per customer stays off.
 */
type SubscriptionSettings = { allow_multiple_subscriptions: boolean; proration_behavior: string } & Record<string, unknown>;
const orgSettings = (await polar<{ subscription_settings: SubscriptionSettings }>('GET', `/organizations/${org[0].id}`)).subscription_settings;
const wantSettings = { allow_multiple_subscriptions: false, proration_behavior: 'next_period' };
if (orgSettings.allow_multiple_subscriptions === wantSettings.allow_multiple_subscriptions && orgSettings.proration_behavior === wantSettings.proration_behavior) {
  log('ok subscription settings (one subscription, changes elsewhere wait for the next cycle)');
} else if (CHECK) log(`would set subscription settings ${JSON.stringify(wantSettings)}`);
else {
  // Every field of subscription_settings is required, so the rest is sent back as it is.
  await polar('PATCH', `/organizations/${org[0].id}`, { subscription_settings: { ...orgSettings, ...wantSettings } });
  log(`set subscription settings ${JSON.stringify(wantSettings)}`);
}

const productIds = await syncProducts();
await syncBenefits(productIds);
const discountIds = await syncDiscounts(productIds);
if (!SANDBOX) await syncWebhook();

if (!CHECK && SANDBOX) {
  const path = join(ROOT, 'deploy/sandbox.local.json');
  const out = {
    $comment: 'Polar sandbox ids for the payment e2e test (scripts/polar-setup.ts --sandbox). Not secrets.',
    POLAR_API_BASE: 'https://sandbox-api.polar.sh',
    ...productIds,
    ...discountIds,
  };
  writeFileSync(path, `${JSON.stringify(out, null, 2)}\n`);
  log(`wrote ${Object.keys(productIds).length + Object.keys(discountIds).length} ids to deploy/sandbox.local.json`);
} else if (!CHECK) {
  const path = configPath();
  const cfg = readDeployConfig<{ workers: { name: string; vars: Record<string, string> }[] }>(path);
  const billing = cfg.workers.find((w: { name: string }) => w.name === BILLING_WORKER);
  billing.vars = { ...billing.vars, ...productIds, ...discountIds };
  writeFileSync(path, `${JSON.stringify(cfg, null, 2)}\n`);
  log(`wrote ${Object.keys(productIds).length + Object.keys(discountIds).length} ids to ${path}; run bun scripts/deploy.ts ${BILLING_WORKER}`);
}
