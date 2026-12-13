// End to end: the limits of the free jackpot (DEC-070, ADR-046) that jackpot-flow.test.ts does not
// reach: the per-address cap, the daily cap and cooldown (by moving a win back in time in the local
// D1), a partly filled pot and an empty pot. Needs identity and billing on the dev stack.
import { Database } from 'bun:sqlite';
import { spawnSync } from 'node:child_process';
import { readdirSync } from 'node:fs';
import { randomBytes } from 'node:crypto';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const ROOT = resolve(import.meta.dir, '../..');
const ID = 'http://127.0.0.1:8788';
const BILL = 'http://127.0.0.1:8789';
const up = await Promise.all([ID, BILL].map((u) => fetch(`${u}/health`, { signal: AbortSignal.timeout(1500) }).then((r) => r.ok).catch(() => false)));
const ready = up.every(Boolean);
const config = JSON.parse(await Bun.file(join(ROOT, 'packages/pricing/jackpot.json')).text());

type Reply = { status: number; json: any };
async function post(base: string, path: string, o: { token?: string; body?: unknown; headers?: Record<string, string> } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', 'Content-Type': 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  const res = await fetch(`${base}${path}`, { method: 'POST', headers, body: JSON.stringify(o.body ?? {}) });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}
async function status(token?: string): Promise<any> {
  const res = await fetch(`${BILL}/v1/jackpot`, { headers: token ? { Authorization: `Bearer ${token}` } : {} });
  return res.json();
}
async function signIn(): Promise<string> {
  const email = `limits-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = randomBytes(32).toString('hex');
  const link = await post(ID, '/v1/auth/magic-link', { body: { email, next: '/jackpot', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  return (await post(ID, '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } })).json.session_token as string;
}
const code = (r: Reply) => r.json?.error?.code;
const ip = () => `203.0.113.${1 + Math.floor(Math.random() * 250)}`;
const spin = (token: string, address: string, body: unknown = {}) => post(BILL, '/v1/jackpot/spin', { token, body, headers: { 'CF-Connecting-IP': address } });

/** Run SQL on the local dev D1 (the Workers keep their data in .dev-state/persist). */
function sql(statement: string): void {
  const r = spawnSync('bunx', ['wrangler', 'd1', 'execute', 'fnchain-core', '--local', '--persist-to', join(ROOT, '.dev-state/persist'), '--command', statement], {
    cwd: join(ROOT, 'packages/billing/workers/billing'),
    encoding: 'utf8',
    env: { ...process.env, WRANGLER_SEND_METRICS: 'false' },
  });
  if (r.status !== 0) throw new Error(`d1 execute failed: ${r.stdout}${r.stderr}`);
}
/** An account's spin limits live in its AccountDO (DEC-070), a SQLite file under .dev-state: move one spin back in time. */
function ageSpin(spinId: string, ms: number): void {
  const dir = join(ROOT, '.dev-state/persist/v3/do/fnchain-billing-account-AccountDO');
  let moved = 0;
  for (const f of readdirSync(dir).filter((x) => x.endsWith('.sqlite') && x !== 'metadata.sqlite')) {
    const db = new Database(join(dir, f));
    try {
      moved += db.run('UPDATE jackpot_log SET at = at - ? WHERE id = ?', [ms, spinId]).changes;
    } catch {
      // a Durable Object of another kind or without the table
    } finally {
      db.close();
    }
  }
  if (moved !== 1) throw new Error(`spin ${spinId} found in ${moved} Durable Objects`);
  sql(`UPDATE jackpot_spin SET created_at = created_at - ${ms} WHERE id = '${spinId}'`);
}
const minutesIntoUtcDay = () => Math.floor((Date.now() % 86_400_000) / 60_000);
const COOLDOWN_BACK_MS = (config.cooldown_minutes + 1) * 60_000;

describe.skipIf(!ready)('free jackpot limits', () => {
  test('one address spins at most ip_daily_spins times a day across accounts; the refused spin is free', async () => {
    const address = ip();
    const sessions = await Promise.all(Array.from({ length: config.ip_daily_spins + 1 }, signIn));
    for (const s of sessions.slice(0, config.ip_daily_spins)) expect((await spin(s, address)).status).toBe(200);
    const over = await spin(sessions.at(-1)!, address);
    expect(over.status).toBe(429);
    expect(code(over)).toBe('jackpot.ip_limit');
    expect(over.json.error.retry_after_s).toBeGreaterThan(0);
    // The refusal used no spin and the account can spin from another address.
    expect((await status(sessions.at(-1))).you.spins_left_today).toBe(config.daily_spins);
    expect((await spin(sessions.at(-1)!, ip())).status).toBe(200);
  }, 120_000);

  test.skipIf(minutesIntoUtcDay() < 130)('the daily cap: a third spin in a UTC day is refused after the cooldown has passed', async () => {
    const s = await signIn();
    const first = await spin(s, ip());
    expect(first.status).toBe(200);
    const wait = await spin(s, ip());
    expect(code(wait)).toBe('jackpot.cooldown');
    // Move the win back past the cooldown (still the same UTC day), then spin the second time.
    ageSpin(first.json.spin.id, COOLDOWN_BACK_MS);
    const second = await spin(s, ip());
    expect(second.status, JSON.stringify(second.json)).toBe(200);
    ageSpin(second.json.spin.id, COOLDOWN_BACK_MS);
    const third = await spin(s, ip());
    expect(third.status).toBe(429);
    expect(code(third)).toBe('jackpot.daily_limit');
    expect(Date.parse(third.json.error.next_spin_at)).toBeGreaterThan(Date.now());
    expect((await status(s)).you.spins_left_today).toBe(0);
  }, 120_000);

  test('a pot holding less than the prize pays what is left; an empty pot is closed and the spin is free', async () => {
    const pot = `${config.id}:human`;
    const before = await status();
    expect(before.pots.find((p: any) => p.id === 'human')).toBeTruthy();
    const keep = Number(before.pots.find((p: any) => p.id === 'human').remaining) * 1000;
    try {
      sql(`UPDATE jackpot_pot SET remaining = 7000 WHERE id = '${pot}'`);
      const s1 = await signIn();
      const partial = await spin(s1, ip());
      expect(partial.status, JSON.stringify(partial.json)).toBe(200);
      expect(Number(partial.json.spin.credits)).toBe(7);
      const after = await status();
      expect(after.pots.find((p: any) => p.id === 'human')).toMatchObject({ remaining: '0', empty: true });
      const s2 = await signIn();
      const empty = await spin(s2, ip());
      expect(empty.status).toBe(410);
      expect(code(empty)).toBe('jackpot.pot_empty');
      expect((await status(s2)).you.spins_left_today).toBe(config.daily_spins);
    } finally {
      sql(`UPDATE jackpot_pot SET remaining = ${keep} WHERE id = '${pot}'`);
    }
  }, 120_000);
});

test.skipIf(ready)('jackpot limits e2e needs identity and billing running', () => {
  expect(ready).toBe(false);
});
