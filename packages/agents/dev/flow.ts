// Proof against the local stack in this folder (see ../README.md): an MCP client
// session over an API key and over an OAuth token, invoke through the stub
// gateway, and raw events through the queue and the indexer into the read API.
//   bun packages/agents/dev/flow.ts
import { createHash, randomBytes } from "node:crypto";

const BASE = process.env.BASE ?? "http://127.0.0.1:8792";
let failures = 0;
function check(name: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok || detail === undefined ? "" : ` ${JSON.stringify(detail).slice(0, 400)}`}`);
  if (!ok) failures++;
}
const same = (a: any, b: any) => a.calls === b.calls && a.failed === b.failed && a.credits === b.credits;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function api(method: string, path: string, opts: { token?: string; body?: unknown; form?: Record<string, string> } = {}) {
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
  const res = await fetch(`${BASE}${path}`, { method, headers, body });
  const text = await res.text();
  let parsed: any = null;
  try {
    parsed = text ? JSON.parse(text) : null;
  } catch {
    parsed = { raw: text };
  }
  return { status: res.status, body: parsed, headers: res.headers };
}

let nextId = 1;
const rpc = (credential: string | undefined, method: string, params?: unknown) =>
  api("POST", "/mcp", { token: credential, body: { jsonrpc: "2.0", id: nextId++, method, params } });
const tool = async (credential: string, name: string, args: unknown) => (await rpc(credential, "tools/call", { name, arguments: args })).body.result;

// Sign in and make a key.
const email = `mcp-${randomBytes(4).toString("hex")}@mail.localhost`;
const browser = randomBytes(32).toString("hex");
const link = await api("POST", "/auth/v1/auth/magic-link", { body: { email, browser, turnstile: "dev" } });
const session = (await api("POST", "/auth/v1/auth/verify", { body: { token: new URL(link.body.dev_link).searchParams.get("token")!, browser } })).body;
const key = (await api("POST", "/auth/v1/keys", { token: session.session_token, body: { name: "mcp", mode: "live" } })).body.secret as string;
const accountId = session.account.id as string;

// 1. Discovery and 401.
const anon = await rpc(undefined, "initialize", {});
check("no credential: 401 with resource_metadata", anon.status === 401 && anon.headers.get("www-authenticate")?.includes('resource_metadata="http://127.0.0.1:8792/.well-known/oauth-protected-resource"') === true && anon.body.error.code === "missing_key", { s: anon.status, h: anon.headers.get("www-authenticate") });
const bad = await rpc("fnchain_live_" + "x".repeat(43), "initialize", {});
check("unknown key: 401 invalid_key", bad.status === 401 && bad.body.error.code === "invalid_key", bad.body);
const junk = await rpc("whatever", "initialize", {});
check("malformed credential: 401", junk.status === 401);
const urlKey = await fetch(`${BASE}/mcp?api_key=${key}`, { method: "POST", headers: { Authorization: `Bearer ${key}`, "Content-Type": "application/json" }, body: "{}" });
check("a key in the URL is rejected", urlKey.status === 400);
for (const p of ["/.well-known/oauth-protected-resource", "/.well-known/oauth-protected-resource/mcp"]) {
  const prm = await api("GET", p);
  check(`protected resource metadata at ${p}`, prm.status === 200 && prm.body.resource === "http://127.0.0.1:8792/mcp" && prm.body.authorization_servers.length === 1 && prm.body.authorization_servers[0] === "http://127.0.0.1:8792/auth", prm.body);
}
const asMeta = await api("GET", "/auth/.well-known/oauth-authorization-server");
check("authorization server issuer matches the resource metadata", asMeta.body.issuer === "http://127.0.0.1:8792/auth");
check("GET /mcp is 405", (await api("GET", "/mcp", { token: key })).status === 405);

// 2. An MCP session with an API key.
const init = await rpc(key, "initialize", { protocolVersion: "2025-06-18", capabilities: {}, clientInfo: { name: "flow", version: "1" } });
check("initialize", init.status === 200 && init.body.result.protocolVersion === "2025-06-18" && init.body.result.serverInfo.name === "fnchain" && init.body.result.capabilities.tools !== undefined, init.body);
const note = await api("POST", "/mcp", { token: key, body: { jsonrpc: "2.0", method: "notifications/initialized" } });
check("notification gets 202", note.status === 202);
const list = await rpc(key, "tools/list");
const names = list.body.result.tools.map((t: any) => t.name);
check("tools/list: exactly the four tools, in order", names.join() === "list_resources,list_resource_actions,get_resource_action_schema,invoke_resource_action", names);
const resources = await tool(key, "list_resources", { query: "decode a transaction" });
check("list_resources ranks by query", resources.structuredContent.resources[0].name === "evm.tx" && resources.structuredContent.resources[0].matches[0].api_id === "evm.tx.decode", resources);
const actions = await tool(key, "list_resource_actions", { resource: "evm.tx" });
check("list_resource_actions", actions.structuredContent.actions.some((a: any) => a.api_id === "evm.tx.decode" && a.credits === "0.001"), actions);
const schema = await tool(key, "get_resource_action_schema", { resource: "evm.tx", action: "decode" });
check("get_resource_action_schema resolves the schemas", schema.structuredContent.input_schema.required[0] === "tx" && schema.structuredContent.endpoint === "POST /v1/evm/tx/decode" && schema.structuredContent.example.input.tx === "0x02", schema);
const v1 = await tool(key, "get_resource_action_schema", { resource: "evm.tx", action: "decode", version: 1 });
check("schema for an older version", v1.structuredContent.major === 1 && v1.structuredContent.status === "deprecated", v1);
const missing = await tool(key, "get_resource_action_schema", { resource: "evm.nope", action: "x" });
check("unknown resource is a tool error", missing.isError === true && missing.structuredContent.code === "agents.unknown_resource", missing);

// 3. Invoke reaches the (stub) gateway with the caller's credential and the mcp channel.
const inv = await tool(key, "invoke_resource_action", { resource: "evm.tx", action: "decode", payload: { tx: "0x02" } });
const seen = inv.structuredContent.seen;
check("invoke reaches the gateway as a normal API call", !inv.isError && seen.method === "POST" && seen.path === "/v1/evm/tx/decode" && seen.credential === "fnchain_l" && seen.payload.tx === "0x02", inv);
check("channel header is honoured because it is signed", seen.signed === true && seen.channel === "mcp", seen);
check("result text is the API summary", inv.content[0].text === "Stub decoded the transaction", inv.content);
check("_meta carries feedback url and credits", inv._meta.feedback_url.includes("/v1/feedback/fb.") && inv._meta.credits_used === "0.001" && inv._meta.credits_remaining === "0.099" && inv._meta.api_version === "evm.tx.decode@1.0.0" && inv._meta.request_id.startsWith("req_"), inv._meta);
const inv1 = await tool(key, "invoke_resource_action", { resource: "evm.tx", action: "decode", payload: {}, version: "v1" });
check("version is sent as Fnchain-Version", inv1.structuredContent.seen.version === "1", inv1);
const credits = await tool(key, "invoke_resource_action", { resource: "evm.tx", action: "decode", payload: { fail: "credits" } });
check("a gateway error comes back as isError with pay_url and feedback", credits.isError === true && credits.structuredContent.pay_url !== undefined && credits._meta.feedback_url.includes("fb.") && credits._meta.credits_used === "0", credits);
const bad2 = await tool(key, "invoke_resource_action", { resource: "evm.tx", action: "decode", payload: { fail: "input" } });
check("a domain error keeps its code", bad2.isError === true && bad2.structuredContent.code === "evm.invalid_hex", bad2);
const chain = await tool(key, "invoke_resource_action", { resource: "multi.tx", action: "build", payload: { chain: "solana" } });
check("{chain} is filled from the payload", chain.structuredContent.seen.path === "/v1/solana/tx/build", chain);
const batch = await api("POST", "/mcp", { token: key, body: [{ jsonrpc: "2.0", id: 91, method: "ping" }, { jsonrpc: "2.0", method: "notifications/initialized" }, { jsonrpc: "2.0", id: 92, method: "tools/list" }] });
check("batches are answered", Array.isArray(batch.body) && batch.body.length === 2);
const notJson = await fetch(`${BASE}/mcp`, { method: "POST", headers: { Authorization: `Bearer ${key}` }, body: "{" });
check("invalid JSON is a JSON-RPC parse error", notJson.status === 400 && (await notJson.json()).error.code === -32700);

// 4. The same session over an OAuth access token.
const redirect = "http://127.0.0.1:8976/cb";
const reg = await api("POST", "/auth/oauth/register", { body: { client_name: "Flow client", redirect_uris: [redirect] } });
const verifier = randomBytes(48).toString("base64url");
const challenge = createHash("sha256").update(verifier).digest().toString("base64url");
const p = { client_id: reg.body.client_id, redirect_uri: redirect, scope: "mcp", state: "s", code_challenge: challenge, code_challenge_method: "S256", response_type: "code", resource: "http://127.0.0.1:8792/mcp" };
const allow = await api("POST", "/auth/v1/oauth/authorize", { token: session.session_token, body: { ...p, decision: "allow", daily_limit_usd_cents: 500 } });
const code = new URL(allow.body.redirect_url).searchParams.get("code")!;
const tok = await api("POST", "/auth/oauth/token", { form: { grant_type: "authorization_code", code, redirect_uri: redirect, client_id: reg.body.client_id, code_verifier: verifier } });
const access = tok.body.access_token as string;
check("OAuth token issued", access?.startsWith("fnchaino_"), tok.body);
const oinit = await rpc(access, "initialize", {});
check("MCP accepts the OAuth access token", oinit.status === 200, oinit.body);
const oinv = await tool(access, "invoke_resource_action", { resource: "evm.tx", action: "decode", payload: { tx: "0x03" } });
check("invoke with the OAuth token forwards it to the gateway", !oinv.isError && oinv.structuredContent.seen.credential === "fnchaino_" && oinv.structuredContent.seen.channel === "mcp", oinv);
await api("POST", "/auth/oauth/revoke", { form: { token: access } });
const revoked = await rpc(access, "tools/list");
check("a revoked token is 401 at once", revoked.status === 401 && revoked.body.error.code === "identity.invalid_token" && revoked.headers.get("www-authenticate") !== null, revoked.body);
await api("DELETE", `/auth/v1/connections/${(await api("GET", "/auth/v1/connections", { token: session.session_token })).body.connections[0].id}`, { token: session.session_token });
const refreshed = await api("POST", "/auth/oauth/token", { form: { grant_type: "refresh_token", refresh_token: tok.body.refresh_token, client_id: reg.body.client_id } });
check("disconnected app cannot refresh", refreshed.status === 400 && refreshed.body.error === "invalid_grant");
const revKey = (await api("DELETE", `/auth/v1/keys/${(await api("GET", "/auth/v1/keys", { token: session.session_token })).body.keys[0].id}`, { token: session.session_token })).body;
const afterKey = await rpc(key, "tools/list");
check("a revoked API key is 401 at once", revKey.key.revoked_at !== null && afterKey.status === 401 && afterKey.body.error.code === "invalid_key", afterKey.body);

// 5. Raw events -> queue -> indexer -> usage_minute -> read API. Events count millicredits; the
// read API answers in credit strings (ADR-029).
const t0 = Math.floor(Date.now() / 60_000) * 60_000;
const ev = (id: string, status: number, credits: number, api = "evm.tx.decode", tsOff = 0, accId = accountId) => ({
  event_id: id, ts: t0 + tsOff, account_id: accId, key_id: "key_flow", mode: "live", api_id: api, api_version: 1, tier: "instant",
  status, credits_list: credits, pricing_version: "p", channel: "http", colo: "", latency_ms: 5,
});
const run = randomBytes(3).toString("hex");
const events = [
  ev(`req_${run}_1`, 200, 1), ev(`req_${run}_2`, 200, 5, "evm.abi.encode"), ev(`req_${run}_3`, 400, 1), ev(`req_${run}_4`, 500, 5, "evm.abi.encode"),
  ev(`req_${run}_5`, 200, 1, "evm.tx.decode", 61_000), ev(`req_${run}_other`, 200, 9, "evm.tx.decode", 0, "acc_somebody_else"), ev(`req_${run}_1`, 200, 1),
];
const q1 = await api("POST", "/dev/events", { body: events });
const q2 = await api("POST", "/dev/events", { body: events.slice(0, 3) });
check("events queued (one batch twice, with a duplicate inside)", q1.body.queued === 7 && q2.body.queued === 3);

const expected = { calls: 5, failed: 2, credits: "0.007" };
let usage: any;
for (let i = 0; i < 40; i++) {
  usage = (await api("GET", "/usage/v1/usage?days=7&mode=live", { token: session.session_token })).body;
  if (usage?.totals?.calls >= expected.calls) break;
  await sleep(1000);
}
check("usage totals appear once and only once", same(usage.totals, expected), usage);
check("usage by day has one row per day with today's calls", usage.days.length === 7 && usage.days[6].calls === 5 && usage.days[0].calls === 0, usage.days);
check("usage by api", usage.by_api[0].api_id === "evm.tx.decode" && usage.by_api[0].calls === 3 && usage.by_api[1].api_id === "evm.abi.encode" && usage.by_api[1].credits === "0.005", usage.by_api);
check("usage by key", usage.by_key.length === 1 && usage.by_key[0].key_id === "key_flow" && usage.by_key[0].calls === 5, usage.by_key);
const calls = (await api("GET", "/usage/v1/usage/calls?limit=3&mode=live", { token: session.session_token })).body.calls;
check("recent calls, newest first, scoped to the account", calls.length === 3 && calls[0].request_id === `req_${run}_5` && calls.every((c: any) => c.request_id.startsWith(`req_${run}`) && !c.request_id.endsWith("other")) && calls[0].credits === "0.001", calls);
const failedCall = (await api("GET", "/usage/v1/usage/calls?limit=50", { token: session.session_token })).body.calls.find((c: any) => c.status === 500);
check("a failed call carries no credits", failedCall?.credits === "0", failedCall);
check("test mode is separate", (await api("GET", "/usage/v1/usage?mode=test", { token: session.session_token })).body.totals.calls === 0);
check("usage needs a session", (await api("GET", "/usage/v1/usage")).status === 401);
const range = await api("GET", "/usage/v1/usage?days=0", { token: session.session_token });
check("range is validated", range.status === 400 && range.body.error.code === "usage.invalid_range", range.body);

// Redelivery after the indexer has already counted them changes nothing.
await api("POST", "/dev/events", { body: events });
await sleep(4000);
const again = (await api("GET", "/usage/v1/usage?days=7", { token: session.session_token })).body;
check("redelivered events change nothing", same(again.totals, expected), again.totals);

// The connection list shows what an agent grant spent today (millicredits / 1000 = cents).
console.log(failures === 0 ? "\nall checks passed" : `\n${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
