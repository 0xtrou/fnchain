/**
 * One-off migration for DEC-066: copy the audit objects written under the account slug
 * (`audit/{slug}/{yyyy}/{mm}/{dd}/{request}.json`, DEC-046) to the account id folder
 * (`{account_id}/{yyyy}/{mm}/{dd}/{request}.json`).
 *
 *   bun scripts/copy-log-keys.ts            dry run: lists what would be copied, changes nothing
 *   bun scripts/copy-log-keys.ts --apply    copies (an object that already exists at the new key is left alone)
 *
 * Old objects are never deleted here. Delete `audit/` by hand once the copy is checked and the
 * new keys are live. The script is safe to run again.
 *
 * Needs CLOUDFLARE_API_TOKEN (D1 read), CLOUDFLARE_ACCOUNT_ID, R2_ACCESS_KEY_ID and
 * R2_SECRET_ACCESS_KEY (an R2 API token with read and write on the bucket). The account ids come from
 * D1 `snapfzz-core` (table `account`, id from deploy/production.json); a slug maps to an id the way
 * `snapfzz_usage_core::audit::account_slug` built it.
 */
import { readFileSync } from 'node:fs';
import { join } from 'node:path';

const BUCKET = 'snapfzz-raw';
const OLD_PREFIX = 'audit/';

/** The slug the old writer made from an account id (same rule as the Rust `account_slug`). */
export function accountSlug(accountId: string): string {
  let out = '';
  for (const c of accountId) {
    if (/[A-Za-z0-9]/.test(c)) out += c.toLowerCase();
    else if (out !== '' && !out.endsWith('-')) out += '-';
  }
  out = out.replace(/-+$/, '');
  return out === '' ? 'unknown' : out;
}

/** The id behind each slug. A slug two ids share cannot be told apart and is left out (and reported). */
export function slugMap(ids: string[]): { map: Map<string, string>; ambiguous: Set<string> } {
  const map = new Map<string, string>();
  const ambiguous = new Set<string>();
  for (const id of ids) {
    const s = accountSlug(id);
    if (map.has(s) && map.get(s) !== id) ambiguous.add(s);
    map.set(s, id);
  }
  for (const s of ambiguous) map.delete(s);
  return { map, ambiguous };
}

/** The new key for an old one, or why there is none. */
export type Plan = { from: string; to: string } | { from: string; skip: 'not-an-audit-key' | 'unknown-account' | 'ambiguous-account' };

export function plan(oldKey: string, map: Map<string, string>, ambiguous: Set<string>): Plan {
  const m = /^audit\/([^/]+)\/(\d{4}\/\d{2}\/\d{2}\/[A-Za-z0-9_-]+\.json)$/.exec(oldKey);
  if (!m) return { from: oldKey, skip: 'not-an-audit-key' };
  const [, slug, rest] = m as unknown as [string, string, string];
  if (ambiguous.has(slug)) return { from: oldKey, skip: 'ambiguous-account' };
  const id = map.get(slug);
  if (!id) return { from: oldKey, skip: 'unknown-account' };
  return { from: oldKey, to: `${id}/${rest}` };
}

function need(name: string): string {
  const v = process.env[name];
  if (!v) throw new Error(`${name} is not set`);
  return v;
}

async function accountIds(token: string, account: string, database: string): Promise<string[]> {
  const ids: string[] = [];
  for (let offset = 0; ; offset += 1000) {
    const res = await fetch(`https://api.cloudflare.com/client/v4/accounts/${account}/d1/database/${database}/query`, {
      method: 'POST',
      headers: { Authorization: `Bearer ${token}`, 'Content-Type': 'application/json' },
      body: JSON.stringify({ sql: 'SELECT id FROM account ORDER BY id LIMIT 1000 OFFSET ?1', params: [offset] }),
    });
    const body = (await res.json()) as { success: boolean; result?: { results: { id: string }[] }[]; errors?: unknown };
    if (!res.ok || !body.success) throw new Error(`D1 query failed: ${JSON.stringify(body.errors ?? res.status)}`);
    const rows = body.result?.[0]?.results ?? [];
    ids.push(...rows.map((r) => r.id));
    if (rows.length < 1000) return ids;
  }
}

async function main(): Promise<void> {
  const apply = process.argv.includes('--apply');
  const account = need('CLOUDFLARE_ACCOUNT_ID');
  const cfg = JSON.parse(readFileSync(join(import.meta.dir, '..', 'deploy', 'production.json'), 'utf8')) as { d1: Record<string, string> };
  const database = cfg.d1['snapfzz-core'];
  if (!database) throw new Error('deploy/production.json has no d1 snapfzz-core');
  const { map, ambiguous } = slugMap(await accountIds(need('CLOUDFLARE_API_TOKEN'), account, database));
  console.log(`${map.size} accounts by slug${ambiguous.size ? `, ${ambiguous.size} ambiguous slugs: ${[...ambiguous].join(', ')}` : ''}`);

  const s3 = new Bun.S3Client({
    accessKeyId: need('R2_ACCESS_KEY_ID'),
    secretAccessKey: need('R2_SECRET_ACCESS_KEY'),
    endpoint: `https://${account}.r2.cloudflarestorage.com`,
    bucket: BUCKET,
  });
  const count = { copied: 0, existing: 0, skipped: 0 };
  const skipped = new Map<string, number>();
  let after: string | undefined;
  for (;;) {
    const page = await s3.list({ prefix: OLD_PREFIX, maxKeys: 1000, ...(after ? { startAfter: after } : {}) });
    const keys = (page.contents ?? []).map((o) => o.key);
    for (const key of keys) {
      const p = plan(key, map, ambiguous);
      if ('skip' in p) {
        count.skipped++;
        skipped.set(p.skip, (skipped.get(p.skip) ?? 0) + 1);
        continue;
      }
      if (await s3.exists(p.to)) {
        count.existing++;
        continue;
      }
      if (apply) await s3.write(p.to, s3.file(p.from));
      else if (count.copied < 20) console.log(`would copy ${p.from} -> ${p.to}`);
      count.copied++;
    }
    if (!page.isTruncated || keys.length === 0) break;
    after = keys[keys.length - 1];
  }
  const verb = apply ? 'copied' : 'would copy';
  console.log(`${verb} ${count.copied}, already at the new key ${count.existing}, skipped ${count.skipped}`);
  for (const [why, n] of skipped) console.log(`  skipped ${n}: ${why}`);
  if (!apply) console.log('dry run: nothing was changed. Run again with --apply to copy.');
}

if (import.meta.main) await main();
