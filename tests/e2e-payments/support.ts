/** Shared helpers for the payment e2e tests: HTTP against the local Workers, credits as integers. */
import { createHmac, randomBytes } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';

/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
export const ROOT = resolve(import.meta.dir, '../..');
const PORTS = { gateway: 8787, identity: 8788, billing: 8789 } as const;
export const url = (n: keyof typeof PORTS) => `http://127.0.0.1:${PORTS[n]}`;
export const pricing = (f: string) => JSON.parse(readFileSync(join(ROOT, 'packages/pricing', f), 'utf8'));

/** Credit strings (`"2999.995"`, ADR-029) and whole-credit config numbers as integer millicredits. */
export function mc(c: string | number | null | undefined): number {
  if (typeof c === 'number') return c * 1000;
  const m = /^(-?)(\d+)(?:\.(\d{1,3}))?$/.exec(c ?? '');
  if (!m) throw new Error(`not a credit amount: ${JSON.stringify(c)}`);
  const v = Number(m[2]) * 1000 + Number((m[3] ?? '').padEnd(3, '0'));
  return m[1] ? -v : v;
}

export type Reply = { status: number; json: any; text: string };
export async function http(base: string, path: string, o: { token?: string; body?: unknown; headers?: Record<string, string>; raw?: string; method?: string } = {}): Promise<Reply> {
  const headers: Record<string, string> = { Accept: 'application/json', ...o.headers };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  const payload = o.raw ?? (o.body === undefined ? undefined : JSON.stringify(o.body));
  if (payload !== undefined) headers['Content-Type'] = 'application/json';
  const res = await fetch(`${base}${path}`, { method: o.method ?? (payload === undefined ? 'GET' : 'POST'), headers, body: payload });
  const text = await res.text();
  let json: any = null;
  try {
    json = JSON.parse(text);
  } catch {
    // not JSON: callers read `text`
  }
  return { status: res.status, json, text };
}

/** Wait until `check` returns a value. */
export async function until<T>(what: string, check: () => Promise<T | undefined>, ms = 60_000): Promise<T> {
  const end = Date.now() + ms;
  for (;;) {
    const v = await check();
    if (v !== undefined) return v;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await Bun.sleep(1500);
  }
}

export type Account = { email: string; session: string; key: string };
/** Polar refuses addresses on domains without mail, so accounts use a disposable inbox domain. */
export async function newAccount(): Promise<Account> {
  const email = `snapfzz-e2e-${Date.now()}-${randomBytes(3).toString('hex')}@mailinator.com`;
  const browser = randomBytes(32).toString('hex');
  const link = await http(url('identity'), '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const session = (await http(url('identity'), '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } })).json.session_token as string;
  const key = (await http(url('identity'), '/v1/keys', { token: session, body: { name: 'payments e2e', mode: 'live' } })).json.secret as string;
  return { email, session, key };
}

/** `GET /v1/billing` with the live balance in millicredits. */
export const billing = async (a: Account) => {
  const j = (await http(url('billing'), '/v1/billing', { token: a.session })).json;
  for (const k of ['monthly', 'bonus', 'prepaid', 'total'] as const) j.balance[k] = mc(j.balance[k]);
  return j;
};

/**
 * Deliver one webhook event to the local billing Worker, signed like Polar signs it (Standard
 * Webhooks: `v1,base64(hmac-sha256(secret, "{id}.{timestamp}.{body}"))`). `tamper` changes the
 * body after signing, to prove a bad signature is refused.
 */
export async function deliver(secret: string, type: string, data: unknown, o: { id?: string; tamper?: boolean } = {}): Promise<Reply & { id: string }> {
  const id = o.id ?? `evt_${randomBytes(8).toString('hex')}`;
  const ts = String(Math.floor(Date.now() / 1000));
  const body = JSON.stringify({ type, timestamp: new Date().toISOString(), data });
  const sig = `v1,${createHmac('sha256', secret).update(`${id}.${ts}.${body}`).digest('base64')}`;
  const r = await http(url('billing'), '/v1/webhooks/polar', {
    raw: o.tamper ? body.replace('"type"', '"type "') : body,
    headers: { 'webhook-id': id, 'webhook-timestamp': ts, 'webhook-signature': sig },
  });
  return { ...r, id };
}
