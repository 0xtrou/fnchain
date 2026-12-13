/**
 * Zone settings (DEC-043) from deploy/zone.json, applied to the zone named by `zone` in the deploy config
 * (deploy/local.json, or --config <path>; ADR-054).
 *   bun scripts/zone.ts          show what differs from the file
 *   bun scripts/zone.ts apply    set every setting that differs
 * Needs CLOUDFLARE_API_TOKEN with Zone Settings edit on the zone, and Bot Management edit for
 * `bot_management` (DEC-047).
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { ROOT, configPath, readDeployConfig, withoutConfigFlag } from './deploy-config';

type Json = string | number | boolean | null | Json[] | { [k: string]: Json };
interface ZoneCfg { settings: Record<string, Json>; bot_management?: Record<string, Json> }
interface CfResponse<T> { success: boolean; errors: { message: string }[]; result: T }

const settings: ZoneCfg = JSON.parse(readFileSync(join(ROOT, 'deploy/zone.json'), 'utf8'));
const zone = readDeployConfig<{ zone?: string }>(configPath()).zone;
if (!zone) throw new Error('the deploy config has no `zone`');
const cfg = { ...settings, zone };
const token = process.env.CLOUDFLARE_API_TOKEN;
if (!token) throw new Error('CLOUDFLARE_API_TOKEN is not set');
const headers = { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' };
const log = (m: string) => console.log(`[zone] ${m}`);

async function cf<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`https://api.cloudflare.com/client/v4${path}`, { ...init, headers });
  const body = (await res.json()) as CfResponse<T>;
  if (!body.success) throw new Error(`${path}: ${body.errors.map((e) => e.message).join('; ')}`);
  return body.result;
}

/** Keys and values in canonical order, so two settings compare equal when they mean the same. */
function canonical(v: Json): string {
  if (Array.isArray(v)) return `[${v.map(canonical).join(',')}]`;
  if (v && typeof v === 'object') return `{${Object.keys(v).sort().map((k) => `${k}:${canonical(v[k] ?? null)}`).join(',')}}`;
  return JSON.stringify(v);
}

async function main(): Promise<void> {
  const apply = withoutConfigFlag(process.argv.slice(2))[0] === 'apply';
  const zones = await cf<{ id: string }[]>(`/zones?name=${encodeURIComponent(cfg.zone)}`);
  const id = zones[0]?.id;
  if (!id) throw new Error(`zone ${cfg.zone} not found`);
  let drift = 0;
  for (const [name, want] of Object.entries(cfg.settings)) {
    const have = (await cf<{ value: Json }>(`/zones/${id}/settings/${name}`)).value;
    if (canonical(have) === canonical(want)) continue;
    drift++;
    log(`${name}: ${canonical(have)} → ${canonical(want)}`);
    if (apply) {
      await cf(`/zones/${id}/settings/${name}`, { method: 'PATCH', body: JSON.stringify({ value: want }) });
      log(`${name}: set`);
    }
  }
  if (cfg.bot_management) {
    const have = await cf<Record<string, Json>>(`/zones/${id}/bot_management`);
    const diff = Object.entries(cfg.bot_management).filter(([k, v]) => canonical(have[k] ?? null) !== canonical(v));
    for (const [k, v] of diff) log(`bot_management.${k}: ${canonical(have[k] ?? null)} → ${canonical(v)}`);
    drift += diff.length;
    if (apply && diff.length > 0) {
      await cf(`/zones/${id}/bot_management`, { method: 'PUT', body: JSON.stringify(cfg.bot_management) });
      log('bot_management: set');
    }
  }
  log(drift === 0 ? 'zone matches deploy/zone.json' : apply ? 'applied' : `${drift} setting(s) differ; run with apply`);
}

await main();
