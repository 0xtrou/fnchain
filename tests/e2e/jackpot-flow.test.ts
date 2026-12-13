// End to end: the free jackpot (DEC-070, ADR-046) against the dev stack (`bun run dev:stack`, at least
// identity and billing). Steps are skipped when a Worker is not running.
import { describe, expect, test } from 'bun:test';
import { createHash, randomBytes } from 'node:crypto';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const PORTS = { identity: 8788, billing: 8789 } as const;
type Name = keyof typeof PORTS;
const url = (n: Name) => `http://127.0.0.1:${PORTS[n]}`;

async function isUp(n: Name): Promise<boolean> {
  try {
    return (await fetch(`${url(n)}/health`, { signal: AbortSignal.timeout(1500) })).ok;
  } catch {
    return false;
  }
}
const up = Object.fromEntries(await Promise.all((Object.keys(PORTS) as Name[]).map(async (n) => [n, await isUp(n)]))) as Record<Name, boolean>;
const ready = up.identity && up.billing;

type Reply = { status: number; json: any }; // eslint-disable-line @typescript-eslint/no-explicit-any -- test replies are checked field by field
async function http(n: Name, path: string, o: { token?: string; body?: unknown; form?: Record<string, string>; headers?: Record<string, string> } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  let body: string | undefined;
  if (o.form) {
    headers['Content-Type'] = 'application/x-www-form-urlencoded';
    body = new URLSearchParams(o.form).toString();
  } else if (o.body !== undefined) {
    headers['Content-Type'] = 'application/json';
    body = JSON.stringify(o.body);
  }
  const res = await fetch(`${url(n)}${path}`, { method: body === undefined ? 'GET' : 'POST', headers, body });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}
const code = (r: Reply) => r.json?.error?.code;
const b64url = (b: Buffer) => b.toString('base64url');

async function signIn(): Promise<string> {
  const email = `jackpot-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = b64url(randomBytes(32));
  const link = await http('identity', '/v1/auth/magic-link', { body: { email, next: '/jackpot', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const v = await http('identity', '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
  return v.json.session_token as string;
}

async function cliToken(session: string): Promise<string> {
  const verifier = b64url(randomBytes(32));
  const params = {
    client_id: 'fnchain-cli', redirect_uri: 'http://127.0.0.1:53682/callback', scope: 'apis usage console', state: 'st',
    code_challenge: b64url(createHash('sha256').update(verifier).digest()), code_challenge_method: 'S256', response_type: 'code',
  };
  const allow = await http('identity', '/v1/oauth/authorize', { token: session, body: { ...params, decision: 'allow' } });
  const c = new URL(allow.json.redirect_url).searchParams.get('code') ?? '';
  const tok = await http('identity', '/oauth/token', { form: { grant_type: 'authorization_code', code: c, redirect_uri: params.redirect_uri, client_id: 'fnchain-cli', code_verifier: verifier } });
  return tok.json.access_token as string;
}

// Each run spins from its own address (wrangler dev passes CF-Connecting-IP on), so the per-IP cap does not
// carry over between runs.
const ipHeaders = { 'CF-Connecting-IP': `198.51.100.${1 + (Date.now() % 250)}` };
const spinAs = (token: string, body: unknown = {}, headers: Record<string, string> = {}) => http('billing', '/v1/jackpot/spin', { token, body, headers: { ...ipHeaders, ...headers } });

const bonus = async (session: string) => Number((await http('billing', '/v1/billing', { token: session })).json.balance.bonus);

describe.skipIf(!ready)('free jackpot (DEC-070)', () => {
  test('public status without a sign-in', async () => {
    const r = await http('billing', '/v1/jackpot');
    expect(r.status).toBe(200);
    expect(r.json.pots.map((p: { id: string }) => p.id)).toEqual(['human', 'agent']);
    expect(r.json.you).toBeNull();
  });

  test('concurrent website spins: one wins, the rest wait, the bonus matches', async () => {
    const session = await signIn();
    const before = await bonus(session);
    const replies = await Promise.all(Array.from({ length: 5 }, () => spinAs(session)));
    const wins = replies.filter((r) => r.status === 200);
    expect(wins).toHaveLength(1);
    for (const r of replies.filter((x) => x.status !== 200)) {
      expect(r.status).toBe(429);
      expect(code(r)).toBe('jackpot.cooldown');
      expect(r.json.error.next_spin_at).toBeTruthy();
    }
    const spin = wins[0]!.json.spin;
    expect(spin.pot).toBe('human');
    expect(Date.parse(spin.expires_at) - Date.parse(spin.created_at)).toBe(4 * 3_600_000);
    expect(await bonus(session)).toBe(before + Number(spin.credits));
    const me = await http('billing', '/v1/jackpot', { token: session });
    expect(me.json.you).toMatchObject({ channel: 'web', pot: 'human', spins_left_today: 1 });
    expect(me.json.you.wins[0].id).toBe(spin.id);
    expect(me.json.recent[0].winner).toMatch(/^j•••@e•••$/);
  });

  test('the same idempotency key returns the same spin and grants once', async () => {
    const session = await signIn();
    const headers = { 'Idempotency-Key': `e2e-${randomBytes(6).toString('hex')}` };
    const a = await spinAs(session, {}, headers);
    const b = await spinAs(session, {}, headers);
    expect(a.status).toBe(200);
    expect(b.status).toBe(200);
    expect(b.json.spin.id).toBe(a.json.spin.id);
    expect(b.json.replayed).toBe(true);
    expect(await bonus(session)).toBe(Number(a.json.spin.credits));
  });

  test('the CLI spins the agent pot; API keys and a wrong pot are refused', async () => {
    const session = await signIn();
    const cli = await cliToken(session);
    const wrong = await spinAs(cli, { pot: 'human' });
    expect(code(wrong)).toBe('jackpot.wrong_channel');
    const r = await spinAs(cli);
    expect(r.status).toBe(200);
    expect(r.json.spin).toMatchObject({ pot: 'agent', channel: 'cli' });
    // The limit is per account: the website now waits too.
    expect(code(await spinAs(session))).toBe('jackpot.cooldown');
    const key = await spinAs('fnchain_live_notarealkey');
    expect(code(key)).toBe('jackpot.wrong_channel');
  });
});

test.skipIf(ready)('free jackpot e2e needs identity and billing running', () => {
  expect(ready).toBe(false);
});
