// End-to-end check of the OAuth flow against a running auth Worker.
//   AUTH=http://127.0.0.1:8788 bun packages/identity/tests/oauth-flow.ts
// Needs the dev secrets from .dev.vars.example (INTERNAL_SECRET, KEY_PEPPER).
import { createHash, createHmac, randomBytes } from "node:crypto";

const AUTH = process.env.AUTH ?? "http://127.0.0.1:8788";
const WEB = process.env.WEB_ORIGIN ?? "http://127.0.0.1:3000";
const INTERNAL_SECRET = process.env.INTERNAL_SECRET ?? "dev-internal-secret";
const KEY_PEPPER = process.env.KEY_PEPPER ?? "dev-key-pepper";
const RESOURCE = process.env.MCP_RESOURCE ?? "http://127.0.0.1:8792/mcp";

let failures = 0;
function check(name: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` ${JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}

const hmac = (secret: string, data: string) => createHmac("sha256", secret).update(data).digest("hex");
const b64url = (b: Buffer) => b.toString("base64url");

async function json(method: string, path: string, opts: { token?: string; body?: unknown; form?: Record<string, string>; internal?: boolean } = {}) {
  const headers: Record<string, string> = {};
  if (opts.token) headers.Authorization = `Bearer ${opts.token}`;
  let body: string | undefined;
  if (opts.form) {
    headers["Content-Type"] = "application/x-www-form-urlencoded";
    body = new URLSearchParams(opts.form).toString();
  } else if (opts.body !== undefined) {
    headers["Content-Type"] = "application/json";
    body = JSON.stringify(opts.body);
  }
  if (opts.internal) {
    // Same string as snapfzz_shared_core::internal: ts, METHOD, path, query, sha256(body).
    const ts = Date.now();
    const [p, q = ""] = path.split("?");
    const digest = createHash("sha256").update(body ?? "").digest("hex");
    headers["X-Snapfzz-Internal"] = `${ts}.${hmac(INTERNAL_SECRET, `${ts}\n${method.toUpperCase()}\n${p}\n${q}\n${digest}`)}`;
  }
  const res = await fetch(`${AUTH}${path}`, { method, headers, body });
  const text = await res.text();
  let parsed: any = null;
  try {
    parsed = text ? JSON.parse(text) : null;
  } catch {
    parsed = { raw: text };
  }
  return { status: res.status, body: parsed, headers: res.headers };
}

const lookup = (token: string) =>
  json("POST", "/internal/tokens/lookup", { internal: true, body: { hash: hmac(KEY_PEPPER, token) } });

// 1. A person signs in.
const email = `oauth-${randomBytes(4).toString("hex")}@example.com`;
const browser = randomBytes(32).toString("hex");
const link = await json("POST", "/v1/auth/magic-link", { body: { email, next: "/app", browser, turnstile: "dev" } });
const loginToken = new URL(link.body.dev_link).searchParams.get("token")!;
const session = await json("POST", "/v1/auth/verify", { body: { token: loginToken, browser } });
const sessionToken: string = session.body.session_token;
const accountId: string = session.body.account.id;
check("signed in", session.status === 200 && sessionToken.startsWith("snapfzzs."));

// 2. Discovery documents.
const meta = await json("GET", "/.well-known/oauth-authorization-server");
check("AS metadata", meta.status === 200 && meta.body.code_challenge_methods_supported[0] === "S256" &&
  meta.body.client_id_metadata_document_supported === true && meta.body.token_endpoint_auth_methods_supported.includes("none") &&
  meta.body.scopes_supported.includes("mcp") && meta.body.scopes_supported.includes("offline_access") &&
  meta.body.authorization_response_iss_parameter_supported === true && !!meta.body.registration_endpoint, meta.body);
check("AS metadata has CORS", meta.headers.get("access-control-allow-origin") === "*");
check("authorization endpoint is the web app", meta.body.authorization_endpoint === `${WEB}/oauth/authorize`);
const pre = await fetch(`${AUTH}/oauth/token`, { method: "OPTIONS" });
check("token endpoint preflight", pre.status === 204 && pre.headers.get("access-control-allow-methods")!.includes("POST"));

// 3. Dynamic client registration.
const redirect = "http://127.0.0.1:8976/oauth/callback";
const reg = await json("POST", "/oauth/register", { body: { client_name: "Test agent", redirect_uris: [redirect], token_endpoint_auth_method: "none", grant_types: ["authorization_code", "refresh_token"] } });
check("DCR 201", reg.status === 201 && reg.body.client_id?.startsWith("cli_") && reg.body.token_endpoint_auth_method === "none", reg.body);
const clientId: string = reg.body.client_id;
const badReg = await json("POST", "/oauth/register", { body: { client_name: "Evil", redirect_uris: ["http://evil.example.com/cb"] } });
check("DCR rejects http redirect", badReg.status === 400 && badReg.body.error === "invalid_redirect_uri", badReg.body);
const badReg2 = await json("POST", "/oauth/register", { body: { redirect_uris: [redirect], token_endpoint_auth_method: "client_secret_basic" } });
check("DCR rejects confidential clients", badReg2.status === 400 && badReg2.body.error === "invalid_client_metadata", badReg2.body);

// 4. Consent: authorize-info, then allow.
const verifier = b64url(randomBytes(48));
const challenge = b64url(createHash("sha256").update(verifier).digest());
const params = (over: Record<string, string> = {}) => ({
  client_id: clientId, redirect_uri: "http://127.0.0.1:51234/oauth/callback", scope: "mcp offline_access usage",
  state: "st ate&1", code_challenge: challenge, code_challenge_method: "S256", response_type: "code", resource: RESOURCE, ...over,
});
const q = (p: Record<string, string>) => new URLSearchParams(p).toString();

const noAuth = await json("GET", `/v1/oauth/authorize-info?${q(params())}`);
check("authorize-info needs a session", noAuth.status === 401);
const info = await json("GET", `/v1/oauth/authorize-info?${q(params())}`, { token: sessionToken });
check("authorize-info", info.status === 200 && info.body.client_name === "Test agent" && info.body.verified === false &&
  info.body.redirect_host === "127.0.0.1" && info.body.scopes.map((s: any) => s.id).join() === "apis,usage", info.body);
const badRedirect = await json("GET", `/v1/oauth/authorize-info?${q(params({ redirect_uri: "https://evil.example.com/cb" }))}`, { token: sessionToken });
check("authorize-info rejects a redirect the client did not register", badRedirect.status === 400 && badRedirect.body.error.field === "redirect_uri", badRedirect.body);
const noPkce = await json("GET", `/v1/oauth/authorize-info?${q(params({ code_challenge_method: "plain" }))}`, { token: sessionToken });
check("PKCE S256 is required", noPkce.status === 400 && noPkce.body.error.field === "code_challenge_method", noPkce.body);
const badRes = await json("GET", `/v1/oauth/authorize-info?${q(params({ resource: "https://other.example.com/mcp" }))}`, { token: sessionToken });
check("other resources are refused", badRes.status === 400 && badRes.body.error.field === "resource", badRes.body);
const badScope = await json("GET", `/v1/oauth/authorize-info?${q(params({ scope: "admin" }))}`, { token: sessionToken });
check("unknown scope is refused", badScope.status === 400 && badScope.body.error.code === "identity.oauth_invalid_scope", badScope.body);
const unknownClient = await json("GET", `/v1/oauth/authorize-info?${q(params({ client_id: "cli_nope" }))}`, { token: sessionToken });
check("unknown client is refused", unknownClient.status === 400 && unknownClient.body.error.field === "client_id", unknownClient.body);

const deny = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "deny", daily_limit_usd_cents: null } });
const denyUrl = new URL(deny.body.redirect_url);
check("deny redirects with access_denied", denyUrl.searchParams.get("error") === "access_denied" && denyUrl.searchParams.get("state") === "st ate&1" &&
  denyUrl.searchParams.get("iss") === meta.body.issuer && !denyUrl.searchParams.get("code"), deny.body);

const allow = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "allow", daily_limit_usd_cents: 500 } });
const cb = new URL(allow.body.redirect_url);
const code = cb.searchParams.get("code")!;
check("allow redirects with code, state and iss", allow.status === 200 && cb.origin === "http://127.0.0.1:51234" && !!code &&
  cb.searchParams.get("state") === "st ate&1" && cb.searchParams.get("iss") === meta.body.issuer, allow.body);
const badLimit = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "allow", daily_limit_usd_cents: 0 } });
check("daily limit is validated", badLimit.status === 400 && badLimit.body.error.field === "daily_limit_usd_cents", badLimit.body);

// 5. Token endpoint.
const tokenForm = (over: Record<string, string>) => ({ grant_type: "authorization_code", code, redirect_uri: "http://127.0.0.1:51234/oauth/callback", client_id: clientId, code_verifier: verifier, resource: RESOURCE, ...over });
const wrongVerifier = await json("POST", "/oauth/token", { form: tokenForm({ code_verifier: b64url(randomBytes(48)) }) });
check("wrong PKCE verifier is invalid_grant", wrongVerifier.status === 400 && wrongVerifier.body.error === "invalid_grant", wrongVerifier.body);
const reuse = await json("POST", "/oauth/token", { form: tokenForm({}) });
check("a code burns on its first try, right or wrong", reuse.status === 400 && reuse.body.error === "invalid_grant", reuse.body);

// A fresh code for the real exchange.
const allow2 = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "allow", daily_limit_usd_cents: 500 } });
const code2 = new URL(allow2.body.redirect_url).searchParams.get("code")!;
const form2 = (over: Record<string, string>) => tokenForm({ code: code2, ...over });
const wrongRedirect = await json("POST", "/oauth/token", { form: form2({ redirect_uri: "http://127.0.0.1:1/other" }) });
check("redirect_uri must match the request", wrongRedirect.status === 400 && wrongRedirect.body.error === "invalid_grant", wrongRedirect.body);
const allow3 = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "allow", daily_limit_usd_cents: 500 } });
const code3 = new URL(allow3.body.redirect_url).searchParams.get("code")!;
const unsupported = await json("POST", "/oauth/token", { form: { grant_type: "password", client_id: clientId } });
check("unsupported grant type", unsupported.status === 400 && unsupported.body.error === "unsupported_grant_type", unsupported.body);
const missing = await json("POST", "/oauth/token", { form: { grant_type: "authorization_code", client_id: clientId } });
check("missing parameters are invalid_request", missing.status === 400 && missing.body.error === "invalid_request", missing.body);
const unknownTokenClient = await json("POST", "/oauth/token", { form: { grant_type: "authorization_code", client_id: "cli_nope", code: "x", code_verifier: verifier, redirect_uri: "x" } });
check("unknown client at the token endpoint is invalid_client", unknownTokenClient.status === 401 && unknownTokenClient.body.error === "invalid_client", unknownTokenClient.body);

const tok = await json("POST", "/oauth/token", { form: tokenForm({ code: code3 }) });
check("token exchange", tok.status === 200 && tok.body.token_type === "Bearer" && tok.body.expires_in === 3600 &&
  tok.body.access_token.startsWith("snapfzzo_") && tok.body.refresh_token.startsWith("snapfzzr_") && tok.body.scope === "apis usage" &&
  tok.headers.get("cache-control") === "no-store", tok.body);
const access: string = tok.body.access_token;
const refresh: string = tok.body.refresh_token;

// 6. The gateway's view: the token resolves to an account and a mode.
const looked = await lookup(access);
check("tokens/lookup resolves the token to KeyInfo", looked.status === 200 && looked.body.account_id === accountId &&
  looked.body.mode === "live" && looked.body.revoked === false && looked.body.key_id.startsWith("agt_") &&
  Object.keys(looked.body).sort().join() === "account_id,key_id,mode,revoked", looked.body);
const noSig = await json("POST", "/internal/tokens/lookup", { body: { hash: hmac(KEY_PEPPER, access) } });
check("tokens/lookup is internal only", noSig.status === 403 && noSig.body.error.code === "internal_only", noSig.body);
const unknown = await lookup("snapfzzo_" + "A".repeat(43));
check("unknown token is identity.invalid_token", unknown.status === 401 && unknown.body.error.code === "identity.invalid_token", unknown.body);

// 7. Connections.
const list = await json("GET", "/v1/connections", { token: sessionToken });
const conn = list.body.connections.find((c: any) => c.id === looked.body.key_id);
check("connection is listed", !!conn && conn.client_name === "Test agent" && conn.daily_limit_usd_cents === 500 &&
  conn.spent_today_usd_cents === 0 && conn.revoked_at === null && conn.scopes.join() === "apis,usage" && conn.last_used_at !== null, list.body);
check("one active connection per client", list.body.connections.filter((c: any) => c.client_id === clientId).length === 1);
const internal = await json("GET", `/internal/connections/${conn.id}`, { internal: true });
check("internal connection read for billing", internal.status === 200 && internal.body.daily_limit_credits === 500_000 &&
  internal.body.account_id === accountId && internal.body.revoked === false, internal.body);
const patched = await json("PATCH", `/v1/connections/${conn.id}`, { token: sessionToken, body: { daily_limit_usd_cents: 1200 } });
check("PATCH sets the daily limit", patched.status === 200 && patched.body.connection.daily_limit_usd_cents === 1200, patched.body);
const unlimited = await json("PATCH", `/v1/connections/${conn.id}`, { token: sessionToken, body: { daily_limit_usd_cents: null } });
check("PATCH null removes the limit", unlimited.body.connection.daily_limit_usd_cents === null, unlimited.body);

// 8. Refresh rotates.
const rf = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: refresh, client_id: clientId } });
check("refresh issues a new pair", rf.status === 200 && rf.body.access_token !== access && rf.body.refresh_token !== refresh && rf.body.scope === "apis usage", rf.body);
const replay = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: refresh, client_id: clientId } });
check("a used refresh token is invalid_grant", replay.status === 400 && replay.body.error === "invalid_grant", replay.body);
const widen = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: rf.body.refresh_token, client_id: clientId, scope: "apis usage pay_links" } });
check("refresh cannot widen scopes", widen.status === 400 && widen.body.error === "invalid_scope", widen.body);
const otherClient = await json("POST", "/oauth/register", { body: { client_name: "Other", redirect_uris: ["https://other.example.com/cb"] } });
const stolen = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: rf.body.refresh_token, client_id: otherClient.body.client_id } });
check("refresh token is bound to its client", stolen.status === 400 && stolen.body.error === "invalid_grant", stolen.body);
const newAccess: string = rf.body.access_token;
check("new access token resolves", (await lookup(newAccess)).body.account_id === accountId);

// 9. Revocation.
const rev = await json("POST", "/oauth/revoke", { form: { token: newAccess } });
check("revoke answers 200", rev.status === 200);
const afterRev = await lookup(newAccess);
check("revoked token is revoked in KeyInfo", afterRev.status === 200 && afterRev.body.revoked === true, afterRev.body);
const revUnknown = await json("POST", "/oauth/revoke", { form: { token: "snapfzzr_nothing" } });
check("revoking an unknown token still answers 200", revUnknown.status === 200);
const afterRevRefresh = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: rf.body.refresh_token, client_id: clientId } });
check("revoking the access token also kills its refresh token", afterRevRefresh.status === 400, afterRevRefresh.body);

// 10. Disconnect kills every token at once.
const allow4 = await json("POST", "/v1/oauth/authorize", { token: sessionToken, body: { ...params(), decision: "allow", daily_limit_usd_cents: 100 } });
const tok2 = await json("POST", "/oauth/token", { form: tokenForm({ code: new URL(allow4.body.redirect_url).searchParams.get("code")! }) });
const reconnected = await lookup(tok2.body.access_token);
check("connecting again reuses the connection", reconnected.body.key_id === conn.id && reconnected.body.revoked === false, reconnected.body);
const gone = await json("DELETE", `/v1/connections/${conn.id}`, { token: sessionToken });
check("DELETE disconnects", gone.status === 200 && gone.body.connection.revoked_at !== null, gone.body);
const dead = await lookup(tok2.body.access_token);
check("disconnected token is revoked at once", dead.body.revoked === true, dead.body);
const deadRefresh = await json("POST", "/oauth/token", { form: { grant_type: "refresh_token", refresh_token: tok2.body.refresh_token, client_id: clientId } });
check("disconnected refresh token is invalid_grant", deadRefresh.status === 400 && deadRefresh.body.error === "invalid_grant", deadRefresh.body);
const other = await json("DELETE", `/v1/connections/${conn.id}`, { token: sessionToken });
check("disconnect is idempotent", other.status === 200);
const nope = await json("DELETE", "/v1/connections/agt_nothing", { token: sessionToken });
check("unknown connection is 404", nope.status === 404, nope.body);

// 11. Existing endpoints still work.
const me = await json("GET", "/v1/me", { token: sessionToken });
const key = await json("POST", "/v1/keys", { token: sessionToken, body: { name: "k", mode: "test" } });
const keyLookup = await json("POST", "/internal/keys/lookup", { internal: true, body: { hash: hmac(KEY_PEPPER, key.body.secret) } });
check("existing auth endpoints are unchanged", me.status === 200 && key.status === 201 && keyLookup.body.mode === "test");

console.log(failures === 0 ? "\nall checks passed" : `\n${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
