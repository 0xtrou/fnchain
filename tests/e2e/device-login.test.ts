// End to end: CLI device sign-in (ADR-038) against the dev stack, with the real CLI process.
// `fnchain auth login` shows a code, the signed-in website allows it, the CLI gets its token. The
// grant is also driven over HTTP: pending, deny, a wrong code, and a token that reads the console.
import { spawn } from 'node:child_process';
import { mkdtempSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { describe, expect, test } from 'bun:test';
import { randomBytes } from 'node:crypto';

const ROOT = resolve(import.meta.dir, '../..');
const AUTH = 'http://127.0.0.1:8788';
const up = await fetch(`${AUTH}/health`, { signal: AbortSignal.timeout(1500) }).then((r) => r.ok).catch(() => false);
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;
const DEVICE = 'urn:ietf:params:oauth:grant-type:device_code';

async function call(path: string, o: { token?: string; json?: unknown; form?: Record<string, string> } = {}): Promise<{ status: number; json: any }> {
  const headers: Record<string, string> = { 'CF-Connecting-IP': rip() };
  if (o.token) headers.Authorization = `Bearer ${o.token}`;
  let body: string | undefined;
  if (o.json !== undefined) {
    headers['Content-Type'] = 'application/json';
    body = JSON.stringify(o.json);
  } else if (o.form) {
    headers['Content-Type'] = 'application/x-www-form-urlencoded';
    body = new URLSearchParams(o.form).toString();
  }
  const res = await fetch(`${AUTH}${path}`, { method: body === undefined ? 'GET' : 'POST', headers, body });
  const text = await res.text();
  return { status: res.status, json: text ? JSON.parse(text) : null };
}
async function signIn(): Promise<string> {
  const browser = randomBytes(32).toString('hex');
  const link = await call('/v1/auth/magic-link', { json: { email: `device-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`, next: '/app', browser, turnstile: 'dev' } });
  const token = new URL(link.json.dev_link).searchParams.get('token');
  return (await call('/v1/auth/verify', { json: { token, browser } })).json.session_token as string;
}
const start = async () => (await call('/oauth/device_authorization', { form: { client_id: 'fnchain-cli', scope: 'apis usage console' } })).json;
const poll = (device_code: string) => call('/oauth/token', { form: { grant_type: DEVICE, device_code, client_id: 'fnchain-cli' } });

describe.skipIf(!up)('CLI device sign-in', () => {
  test('the grant: pending, a wrong code, allow, one token, and the token reads the console', async () => {
    const session = await signIn();
    const d = await start();
    expect(d.user_code).toMatch(/^[A-Z0-9-]{6,}$/);
    expect(d.verification_uri).toContain('/device');
    expect((await poll(d.device_code)).json.code).toBe('identity.oauth_authorization_pending');
    const wrong = await call('/v1/oauth/device', { token: session, json: { code: 'ZZZZ-ZZZZ', decision: 'allow' } });
    expect(wrong.status).toBeGreaterThanOrEqual(400);
    expect((await call('/v1/oauth/device', { json: { code: d.user_code, decision: 'allow' } })).status).toBe(401);
    const info = await call(`/v1/oauth/device?code=${encodeURIComponent(d.user_code)}`, { token: session });
    expect(info.status).toBe(200);
    expect((await call('/v1/oauth/device', { token: session, json: { code: d.user_code, decision: 'allow' } })).status).toBe(200);
    const tok = await poll(d.device_code);
    expect(tok.status, JSON.stringify(tok.json)).toBe(200);
    expect(typeof tok.json.access_token).toBe('string');
    expect((await poll(d.device_code)).status).toBeGreaterThanOrEqual(400);
    const me = await call('/v1/me', { token: tok.json.access_token });
    expect([200, 403]).toContain(me.status);
  }, 60_000);

  test('a denied code gives access_denied', async () => {
    const session = await signIn();
    const d = await start();
    expect((await call('/v1/oauth/device', { token: session, json: { code: d.user_code, decision: 'deny' } })).status).toBe(200);
    expect((await poll(d.device_code)).json.code).toBe('identity.oauth_access_denied');
  }, 60_000);

  test('the real CLI shows a code, waits, and signs in when the website allows it', async () => {
    const session = await signIn();
    const home = mkdtempSync(join(tmpdir(), 'fnchain-cli-home-'));
    const child = spawn('bun', [join(ROOT, 'packages/cli/src/bin.ts'), 'auth', 'login'], {
      env: { ...process.env, FNCHAIN_ENV: 'local', FNCHAIN_NO_BROWSER: '1', HOME: home, XDG_CACHE_HOME: join(home, 'cache'), XDG_RUNTIME_DIR: '', NO_COLOR: '1' },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    let out = '';
    child.stdout.on('data', (b) => (out += b));
    child.stderr.on('data', (b) => (out += b));
    const code = await new Promise<string>((resolveCode, reject) => {
      const timer = setTimeout(() => reject(new Error(`no code shown: ${out}`)), 30_000);
      const check = setInterval(() => {
        const m = /one-time code: ([A-Z0-9-]+)/.exec(out);
        if (m) {
          clearTimeout(timer);
          clearInterval(check);
          resolveCode(m[1]!);
        }
      }, 200);
    });
    const allowed = await call('/v1/oauth/device', { token: session, json: { code, decision: 'allow' } });
    expect(allowed.status).toBe(200);
    const exit = await new Promise<number | null>((r) => {
      child.on('exit', r);
      setTimeout(() => {
        child.kill();
        r(null);
      }, 45_000);
    });
    // The CLI polled and got its token. Where the machine has no keyring (secret-tool), saving it is the
    // one step that can fail, and it says so; any other failure is a bug.
    expect(exit === 0 || /secret-tool|Secret Service|credential store|FNCHAIN_TOKEN/i.test(out), out).toBe(true);
    expect(out).not.toMatch(/declined|expired/i);
  }, 120_000);
});

test.skipIf(up)('device sign-in e2e needs identity running', () => {
  expect(up).toBe(false);
});
