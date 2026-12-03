// Validates config/pricing/*.json against each other and the API catalog.
// Usage: pnpm config:check
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const load = <T>(p: string): T => JSON.parse(readFileSync(join(root, p), 'utf8')) as T;

interface Tier { id: string; credits: number | null; quoted?: boolean }
interface Plan { id: string; benefit_slots: number; gacha_pulls_month: number; gacha_monthly_guarantee: string | null; tiers_allowed: string[] }
interface Benefit { id: string; min_plan: string }
interface Rarity { id: string; weight: number }
interface Reward { id: string; rarity: string; effect: { type: string; benefit?: string; api?: string; tier?: string } }

const tiers = load<{ tiers: Tier[] }>('config/pricing/credit-tiers.json').tiers;
const plans = load<{ plans: Plan[] }>('config/pricing/plans.json').plans;
const benefits = load<{ benefits: Benefit[] }>('config/pricing/benefits.json').benefits;
const gacha = load<{ rarities: Rarity[]; rewards: Reward[] }>('config/pricing/gacha.json');
const apis = load<{ apis: { id: string; credit_tier: string }[] }>('docs/catalog/apis.json').apis;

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

if (plans.length !== 3) errors.push(`plans: expected exactly 3 plans (ADR-0004), found ${plans.length}`);
for (const t of tiers) if (t.credits === null && !t.quoted) errors.push(`tier ${t.id}: credits is null but not quoted`);
for (const p of plans) {
  for (const t of p.tiers_allowed) if (!tierIds.has(t)) errors.push(`plan ${p.id}: unknown tier ${t}`);
  if (p.gacha_monthly_guarantee && !rarityIds.includes(p.gacha_monthly_guarantee)) errors.push(`plan ${p.id}: unknown rarity ${p.gacha_monthly_guarantee}`);
}
for (const b of benefits) if (!planIds.includes(b.min_plan)) errors.push(`benefit ${b.id}: unknown min_plan ${b.min_plan}`);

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

if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}
console.log(`config ok: ${tiers.length} tiers, ${plans.length} plans, ${benefits.length} benefits, ${gacha.rewards.length} gacha rewards, ${apis.length} apis`);
