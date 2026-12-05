// Validates packages/pricing/*.json against each other and the API catalog.
// Usage: bun run config:check
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const load = <T>(p: string): T => JSON.parse(readFileSync(join(root, p), 'utf8')) as T;

interface Tier { id: string; credits: number | null; quoted?: boolean }
interface Plan { id: string; benefit_slots: number; gacha_pulls_month: number; gacha_monthly_guarantee: string | null; tiers_allowed: string[] }
interface Benefit { id: string; min_plan: string; name: string; effect?: { type: string; api?: string; apis?: string[] } }
interface Rarity { id: string; weight: number }
interface Offer { billing: string; percent_off: number; duration_months: number }
interface Promotion { id: string; starts_at: string; ends_at: string; plans: string[]; offers: Offer[] }
interface Reward { id: string; rarity: string; effect: { type: string; benefit?: string; api?: string; tier?: string } }

const tiers = load<{ tiers: Tier[] }>('credit-tiers.json').tiers;
const plans = load<{ plans: Plan[] }>('plans.json').plans;
const benefits = load<{ benefits: Benefit[] }>('benefits.json').benefits;
const gacha = load<{ rarities: Rarity[]; rewards: Reward[] }>('gacha.json');
const promotions = load<{ promotions: Promotion[] }>('promotions.json').promotions;
const apis = load<{ apis: { id: string; credit_tier: string }[] }>('../catalog/apis.json').apis;

const errors: string[] = [];
const tierIds = new Set(tiers.map((t) => t.id));
const planIds = plans.map((p) => p.id);
const rarityIds = gacha.rarities.map((r) => r.id);
const benefitIds = new Set(benefits.map((b) => b.id));
const apiIds = new Set(apis.map((a) => a.id));

const unique = (label: string, ids: string[]): void => {
  const seen = new Set<string>();
  for (const id of ids) {
    if (seen.has(id)) errors.push(`${label}: duplicate id ${id}`);
    seen.add(id);
  }
};
unique('tiers', tiers.map((t) => t.id));
unique('plans', planIds);
unique('benefits', benefits.map((b) => b.id));
unique('rewards', gacha.rewards.map((r) => r.id));

if (plans.length !== 3) errors.push(`plans: expected exactly 3 plans (ADR-004), found ${plans.length}`);
for (const t of tiers) if (t.credits === null && !t.quoted) errors.push(`tier ${t.id}: credits is null but not quoted`);
for (const p of plans) {
  for (const t of p.tiers_allowed) if (!tierIds.has(t)) errors.push(`plan ${p.id}: unknown tier ${t}`);
  if (p.gacha_monthly_guarantee && !rarityIds.includes(p.gacha_monthly_guarantee)) errors.push(`plan ${p.id}: unknown rarity ${p.gacha_monthly_guarantee}`);
}
const benefitEffects = new Set(['free_apis', 'credits_multiplier', 'rate_multiplier', 'monthly_free_calls', 'monthly_quota', 'rollover', 'x402_plan_price', 'retention_days', 'priority_queue', 'white_label', 'service', 'sla']);
for (const b of benefits) {
  if (!planIds.includes(b.min_plan)) errors.push(`benefit ${b.id}: unknown min_plan ${b.min_plan}`);
  if (!b.name) errors.push(`benefit ${b.id}: missing English name`);
  if (!b.effect) errors.push(`benefit ${b.id}: missing effect`);
  else {
    if (!benefitEffects.has(b.effect.type)) errors.push(`benefit ${b.id}: unknown effect type ${b.effect.type}`);
    for (const api of [...(b.effect.apis ?? []), ...(b.effect.api ? [b.effect.api] : [])]) {
      if (!apiIds.has(api)) errors.push(`benefit ${b.id}: unknown api ${api}`);
    }
  }
}

const weight = gacha.rarities.reduce((s, r) => s + r.weight, 0);
if (Math.abs(weight - 100) > 1e-9) errors.push(`gacha: rarity weights sum to ${weight}, expected 100`);
for (const rarity of rarityIds) {
  if (!gacha.rewards.some((r) => r.rarity === rarity)) errors.push(`gacha: rarity ${rarity} has no rewards`);
}
for (const r of gacha.rewards) {
  if (!rarityIds.includes(r.rarity)) errors.push(`reward ${r.id}: unknown rarity ${r.rarity}`);
  if (r.effect.benefit && !benefitIds.has(r.effect.benefit)) errors.push(`reward ${r.id}: unknown benefit ${r.effect.benefit}`);
  if (r.effect.api && !apiIds.has(r.effect.api)) errors.push(`reward ${r.id}: unknown api ${r.effect.api}`);
  if (r.effect.tier && !tierIds.has(r.effect.tier)) errors.push(`reward ${r.id}: unknown tier ${r.effect.tier}`);
}
for (const a of apis) if (!tierIds.has(a.credit_tier)) errors.push(`api ${a.id}: unknown credit_tier ${a.credit_tier}`);

unique('promotions', promotions.map((p) => p.id));
const byStart = [...promotions].sort((a, b) => Date.parse(a.starts_at) - Date.parse(b.starts_at));
byStart.forEach((p, i) => {
  const start = Date.parse(p.starts_at), end = Date.parse(p.ends_at);
  if (Number.isNaN(start) || Number.isNaN(end)) errors.push(`promotion ${p.id}: invalid starts_at or ends_at`);
  else if (end <= start) errors.push(`promotion ${p.id}: ends_at must be after starts_at`);
  const prev = byStart[i - 1];
  if (prev && Date.parse(prev.ends_at) > start) errors.push(`promotion ${p.id}: overlaps ${prev.id}`);
  for (const id of p.plans) if (!planIds.includes(id)) errors.push(`promotion ${p.id}: unknown plan ${id}`);
  const billings = p.offers.map((o) => o.billing);
  if (new Set(billings).size !== billings.length) errors.push(`promotion ${p.id}: one offer per billing period`);
  for (const o of p.offers) {
    if (o.billing !== 'monthly' && o.billing !== 'yearly') errors.push(`promotion ${p.id}: unknown billing ${o.billing}`);
    if (!Number.isInteger(o.percent_off) || o.percent_off < 1 || o.percent_off > 90) errors.push(`promotion ${p.id}: percent_off must be a whole number from 1 to 90`);
    if (!Number.isInteger(o.duration_months) || o.duration_months < 1) errors.push(`promotion ${p.id}: duration_months must be a positive whole number`);
  }
});

if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`config ok: ${tiers.length} tiers, ${plans.length} plans, ${benefits.length} benefits, ${gacha.rewards.length} gacha rewards, ${promotions.length} promotions, ${apis.length} apis`);
