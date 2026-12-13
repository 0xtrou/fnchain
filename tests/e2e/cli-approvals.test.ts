// The Fnchain CLI against the running local stack (ADR-036): sign-in with the built-in
// `fnchain-cli` client and the `console` scope, reads with the CLI token, and sensitive
// changes that only go through with an approval given on the website, once.
//
//   bun run dev:stack --detach && bun run test:e2e
import { createHash, randomBytes } from 'node:crypto';
import { describe, expect, test } from 'bun:test';
/** The sign-in burst limit is per address (ADR-033): each test account signs in from its own. */
const rip = () => `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}`;

const PORTS = { identity: 8788, billing: 8789, usage: 8790, feedback: 8791 } as const;
type Name = keyof typeof PORTS;
const url = (n: Name) => `http://127.0.0.1:${PORTS[n]}`;

async function isUp(n: Name): Promise<boolean> {
  try {
    await fetch(`${url(n)}/health`, { signal: AbortSignal.timeout(1500) });
    return true;
  } catch {
    return false;
  }
}
const up = Object.fromEntries(await Promise.all((Object.keys(PORTS) as Name[]).map(async (n) => [n, await isUp(n)]))) as Record<Name, boolean>;

function step(name: string, needs: Name[], fn: () => Promise<void>, timeout = 30_000) {
  const missing = needs.filter((n) => !up[n]);
  if (missing.length > 0) test.skip(`${name} (waits on: ${missing.join(', ')})`, fn);
  else test(name, fn, timeout);
}

type Reply = { status: number; json: any };
async function http(n: Name, path: string, o: { method?: string; token?: string; body?: unknown; headers?: Record<string, string>; form?: Record<string, string> } = {}): Promise<Reply> {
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
  const res = await fetch(`${url(n)}${path}`, { method: o.method ?? (body === undefined ? 'GET' : 'POST'), headers, body });
  const text = await res.text();
  let json: any = null;
  try {
    json = JSON.parse(text);
  } catch {
    // not JSON
  }
  return { status: res.status, json };
}
const code = (r: Reply) => r.json?.error?.code ?? r.json?.error;

const b64url = (b: Buffer) => b.toString('base64url');

async function signIn(): Promise<string> {
  const email = `cli-${Date.now()}-${randomBytes(3).toString('hex')}@mail.localhost`;
  const browser = b64url(randomBytes(32));
  const link = await http('identity', '/v1/auth/magic-link', { body: { email, next: '/app', browser, turnstile: 'dev' }, headers: { 'CF-Connecting-IP': rip() } });
  expect(link.status).toBe(200);
  const token = new URL(link.json.dev_link).searchParams.get('token');
  const v = await http('identity', '/v1/auth/verify', { body: { token, browser }, headers: { 'CF-Connecting-IP': rip() } });
  expect(v.status).toBe(200);
  return v.json.session_token as string;
}

/** The CLI's sign-in: PKCE, consent on the website (here: the session approves), code for tokens. */
async function cliLogin(session: string, scope = 'apis usage console', clientId = 'fnchain-cli') {
  const verifier = b64url(randomBytes(32));
  const challenge = b64url(createHash('sha256').update(verifier).digest());
  const params = {
    client_id: clientId,
    redirect_uri: 'http://127.0.0.1:53682/callback',
    scope,
    state: 'st',
    code_challenge: challenge,
    code_challenge_method: 'S256',
    response_type: 'code',
  };
  const info = await http('identity', `/v1/oauth/authorize-info?${new URLSearchParams(params)}`, { token: session });
  if (info.status !== 200) return { info };
  const allow = await http('identity', '/v1/oauth/authorize', { token: session, body: { ...params, decision: 'allow' } });
  expect(allow.status).toBe(200);
  const back = new URL(allow.json.redirect_url);
  const tok = await http('identity', '/oauth/token', {
    form: { grant_type: 'authorization_code', code: back.searchParams.get('code') ?? '', redirect_uri: params.redirect_uri, client_id: clientId, code_verifier: verifier },
  });
  expect(tok.status).toBe(200);
  return { info, access: tok.json.access_token as string, refresh: tok.json.refresh_token as string };
}

describe('Fnchain CLI (ADR-036)', () => {
  let session = '';
  let cli = '';

  step('the built-in CLI client signs in with the console scope', ['identity'], async () => {
    session = await signIn();
    const r = await cliLogin(session);
    expect(r.info.json.client_name).toBe('Fnchain CLI');
    expect(r.info.json.verified).toBe(true);
    expect(r.info.json.scopes.map((s: { id: string }) => s.id)).toEqual(['apis', 'usage', 'console']);
    expect(r.access?.startsWith('fnchaino_')).toBe(true);
    cli = r.access ?? '';
  });

  step('another app cannot ask for the console scope', ['identity'], async () => {
    const reg = await http('identity', '/oauth/register', { body: { client_name: 'Other', redirect_uris: ['http://127.0.0.1/cb'] } });
    expect(reg.status).toBe(201);
    const r = await cliLogin(session, 'apis console', reg.json.client_id);
    expect(r.info.status).toBe(400);
    expect(code(r.info)).toBe('identity.oauth_invalid_scope');
  });

  step('the CLI token reads the console', ['identity', 'usage', 'billing', 'feedback'], async () => {
    const me = await http('identity', '/v1/me', { token: cli });
    expect(me.status).toBe(200);
    expect(me.json.auth.via).toBe('cli');
    expect(me.json.auth.scopes).toContain('console');
    expect((await http('identity', '/v1/keys', { token: cli })).status).toBe(200);
    expect((await http('identity', '/v1/connections', { token: cli })).status).toBe(200);
    expect((await http('identity', '/v1/passkeys', { token: cli })).status).toBe(200);
    expect((await http('usage', '/v1/usage', { token: cli })).status).toBe(200);
    expect((await http('billing', '/v1/billing', { token: cli })).status).toBe(200);
    expect((await http('feedback', '/v1/feedback/tickets', { token: cli })).status).toBe(200);
  });

  step('website-only actions refuse the CLI token', ['identity'], async () => {
    const r = await http('identity', '/v1/passkeys/options', { token: cli, body: {} });
    expect(r.status).toBe(403);
    expect(code(r)).toBe('identity.session_required');
  });

  step('a key needs an approval, which works once and only for that change', ['identity'], async () => {
    const body = { name: 'from cli', mode: 'test' };
    const bare = await http('identity', '/v1/keys', { token: cli, body });
    expect(bare.status).toBe(403);
    expect(code(bare)).toBe('identity.approval_required');

    const req = await http('identity', '/v1/approvals', { token: cli, body: { action: 'keys.create', payload: body } });
    expect(req.status).toBe(201);
    const a = req.json.approval;
    expect(a.status).toBe('pending');
    expect(a.summary).toBe('Create a test API key named "from cli".');
    expect(a.url).toContain(`/app/approvals/${a.id}`);

    const early = await http('identity', '/v1/keys', { token: cli, body, headers: { 'Fnchain-Approval': a.id } });
    expect(code(early)).toBe('identity.approval_invalid');

    const self = await http('identity', `/v1/approvals/${a.id}/approve`, { token: cli, body: {} });
    expect(code(self)).toBe('identity.session_required');

    const ok = await http('identity', `/v1/approvals/${a.id}/approve`, { token: session, body: {} });
    expect(ok.status).toBe(200);
    expect(ok.json.approval.status).toBe('approved');

    const other = await http('identity', '/v1/keys', { token: cli, body: { name: 'other', mode: 'live' }, headers: { 'Fnchain-Approval': a.id } });
    expect(code(other)).toBe('identity.approval_invalid');

    const made = await http('identity', '/v1/keys', { token: cli, body, headers: { 'Fnchain-Approval': a.id } });
    expect(made.status).toBe(201);
    expect(made.json.secret.startsWith('fnchain_test_')).toBe(true);

    const again = await http('identity', '/v1/keys', { token: cli, body, headers: { 'Fnchain-Approval': a.id } });
    expect(code(again)).toBe('identity.approval_invalid');
    expect((await http('identity', `/v1/approvals/${a.id}`, { token: cli })).json.approval.status).toBe('used');
  });

  step('a denied or cancelled request cannot be used', ['identity'], async () => {
    const file = async () => (await http('identity', '/v1/approvals', { token: cli, body: { action: 'keys.create', payload: { name: 'x', mode: 'test' } } })).json.approval.id as string;
    const denied = await file();
    expect((await http('identity', `/v1/approvals/${denied}/deny`, { token: session, body: {} })).json.approval.status).toBe('denied');
    expect((await http('identity', `/v1/approvals/${denied}/approve`, { token: session, body: {} })).status).toBe(409);
    const cancelled = await file();
    expect((await http('identity', `/v1/approvals/${cancelled}`, { token: cli, method: 'DELETE' })).json.approval.status).toBe('cancelled');
    const used = await http('identity', '/v1/keys', { token: cli, body: { name: 'x', mode: 'test' }, headers: { 'Fnchain-Approval': cancelled } });
    expect(code(used)).toBe('identity.approval_invalid');
    const list = await http('identity', '/v1/approvals', { token: session });
    expect(list.json.approvals.length).toBeGreaterThanOrEqual(3);
  });

  step('billing changes from the CLI need an approval too', ['identity', 'billing'], async () => {
    const bare = await http('billing', '/v1/billing/topup', { token: cli, body: { credits: '1000' } });
    expect(bare.status).toBe(403);
    expect(code(bare)).toBe('identity.approval_required');
    const a = (await http('identity', '/v1/approvals', { token: cli, body: { action: 'billing.topup', payload: { credits: 1000 } } })).json.approval;
    await http('identity', `/v1/approvals/${a.id}/approve`, { token: session, body: {} });
    const wrong = await http('billing', '/v1/billing/topup', { token: cli, body: { credits: '2000' }, headers: { 'Fnchain-Approval': a.id } });
    expect(code(wrong)).toBe('identity.approval_invalid');
    const b = (await http('identity', '/v1/approvals', { token: cli, body: { action: 'billing.topup', payload: { credits: '1000' } } })).json.approval;
    await http('identity', `/v1/approvals/${b.id}/approve`, { token: session, body: {} });
    const paid = await http('billing', '/v1/billing/topup', { token: cli, body: { credits: '1000' }, headers: { 'Fnchain-Approval': b.id } });
    expect(paid.status).toBe(200);
    expect(typeof paid.json.checkout_url).toBe('string');
  });

  step('the website session still changes things directly', ['identity'], async () => {
    const r = await http('identity', '/v1/keys', { token: session, body: { name: 'web', mode: 'test' } });
    expect(r.status).toBe(201);
    expect(code(await http('identity', '/v1/approvals', { token: session, body: { action: 'keys.create', payload: { name: 'w', mode: 'test' } } }))).toBe('conflict');
  });

  step('disconnecting the CLI ends its token', ['identity'], async () => {
    const me = await http('identity', '/v1/me', { token: cli });
    const id = me.json.auth.connection_id as string;
    expect((await http('identity', `/v1/connections/${id}`, { token: session, method: 'DELETE' })).status).toBe(200);
    const after = await http('identity', '/v1/me', { token: cli });
    expect(after.status).toBe(401);
  });
});
