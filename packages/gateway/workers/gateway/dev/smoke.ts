// Dev only. Proves the gateway and feedback lifecycle against the local stack
// (gateway + billing stub + evm stub + identity + feedback in one wrangler dev).
//   bun dev/seed.ts && bunx wrangler dev ... (see packages/gateway/README.md)
//   bun dev/smoke.ts
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { ACCOUNT_ID, GATEWAY, LIVE_KEY, REVOKED_KEY, SESSION_EXP, TEST_KEY, sessionToken } from "./dev";

interface Version {
  major: number;
  status: string;
  credit_tier: string;
  sunset_at?: string | null;
}
interface Api {
  id: string;
  endpoint: string;
  chain: string;
  versions?: Version[];
}

const root = resolve(import.meta.dir, "../../../..");
const catalog = JSON.parse(readFileSync(resolve(root, "catalog/apis.json"), "utf8")) as { apis: Api[] };
const tiers = JSON.parse(readFileSync(resolve(root, "pricing/credit-tiers.json"), "utf8")) as {
  tiers: { id: string; credits: string | null }[];
};
/** Tier price in millicredits: config holds credit strings ("0.005", ADR-029). */
const price = (tier: string) => {
  const [whole = "0", frac = ""] = (tiers.tiers.find((t) => t.id === tier)?.credits ?? "0").split(".");
  return Number(whole) * 1000 + Number(frac.padEnd(3, "0"));
};
/** Millicredits as the credit string the gateway sends in `X-Credits-*`. */
const cr = (mc: number) => {
  const frac = String(Math.abs(mc) % 1000).padStart(3, "0").replace(/0+$/, "");
  return `${mc < 0 ? "-" : ""}${Math.floor(Math.abs(mc) / 1000)}${frac ? `.${frac}` : ""}`;
};

const api = catalog.apis.find((a) => a.chain === "evm" && a.versions?.length && !a.endpoint.includes("(job"));
if (!api?.versions) throw new Error("no EVM API with versions in packages/catalog/apis.json");
const path = api.endpoint.split(" ")[1];
const defaultVersion = api.versions.filter((v) => v.status === "stable").sort((a, b) => b.major - a.major)[0] ?? api.versions[0];
const deprecated = api.versions.find((v) => v.status === "deprecated");

let failures = 0;
function check(name: string, ok: boolean, detail?: unknown) {
  console.log(`${ok ? "ok  " : "FAIL"} ${name}${ok ? "" : ` -> ${JSON.stringify(detail)}`}`);
  if (!ok) failures++;
}

// Request ids of every call that carried a valid key: each must produce one raw event.
const authed: string[] = [];
async function call(body: unknown, init: { key?: string | null; headers?: Record<string, string>; count?: boolean } = {}) {
  const headers: Record<string, string> = { "content-type": "application/json", ...init.headers };
  const key = init.key === undefined ? TEST_KEY : init.key;
  if (key) headers.authorization = `Bearer ${key}`;
  const res = await fetch(GATEWAY + path, { method: "POST", headers, body: JSON.stringify(body) });
  const text = await res.text();
  const json = text ? JSON.parse(text) : null;
  const rid = res.headers.get("x-request-id") ?? "";
  if (key && init.count !== false && key !== "fnchain_test_bad") authed.push(rid);
  return { res, json, rid, h: (n: string) => res.headers.get(n) };
}

const peekTarget = `${ACCOUNT_ID}:test`;
async function peek() {
  const r = await call({ peek: peekTarget });
  return r.json as { state: { balance: number; reservations: number }; events: Record<string, unknown>[] };
}

// 0. health and CORS
{
  const r = await fetch(`${GATEWAY}/health`);
  check("GET /health", r.status === 200 && (await r.json()).domain === "gateway");
  const o = await fetch(GATEWAY + path, { method: "OPTIONS" });
  check("OPTIONS has CORS", o.status === 204 && (o.headers.get("access-control-expose-headers") ?? "").includes("X-Feedback-Url"));
}

// 1. errors before the account is known: no charge, still a feedback URL
{
  const r = await call({}, { key: null });
  check("no key -> 401 missing_key", r.res.status === 401 && r.json.error.code === "missing_key", r.json);
  check("error carries feedback_url", r.json.error.feedback_url === r.h("x-feedback-url") && r.json.error.request_id === r.rid);
  const bad = await call({}, { key: "fnchain_test_bad" });
  check("malformed key -> 401 invalid_key", bad.res.status === 401 && bad.json.error.code === "invalid_key", bad.json);
  const unknown = await call({}, { key: `fnchain_test_${"U".repeat(43)}`, count: false });
  check("unknown key -> 401 invalid_key", unknown.res.status === 401 && unknown.json.error.code === "invalid_key", unknown.json);
  const revoked = await call({}, { key: REVOKED_KEY, count: false });
  check("revoked key -> 401 invalid_key", revoked.res.status === 401 && revoked.json.error.code === "invalid_key", revoked.json);
  const nf = await fetch(`${GATEWAY}/v1/nope/nothing`, { method: "POST", headers: { authorization: `Bearer ${TEST_KEY}` } });
  check("unknown route -> 404 route_not_found", nf.status === 404 && (await nf.json()).error.code === "route_not_found");
}

// 2. success: headers, charge, event
const first = await call({ hello: "world" });
const cost = price(defaultVersion.credit_tier);
let balance = 100;
{
  const { res, json, h } = first;
  check("success 200 and echo", res.status === 200 && json.echo?.hello === "world", json);
  check("X-Api-Version", (h("x-api-version") ?? "").startsWith(`${api.id}@${defaultVersion.major}`), h("x-api-version"));
  check("X-Credits-Used is the version's tier price", h("x-credits-used") === cr(cost), h("x-credits-used"));
  balance -= cost;
  check("X-Credits-Remaining", h("x-credits-remaining") === cr(balance), h("x-credits-remaining"));
  check("X-Feedback-Url", (h("x-feedback-url") ?? "").startsWith(`${GATEWAY}/v1/feedback/fb.`), h("x-feedback-url"));
  check("CORS on responses", h("access-control-allow-origin") === "*");
  check("no Deprecation on the current version", h("deprecation") === null);
}

// 3. failed calls are released: no charge
for (const [fail, status, code] of [
  ["input", 400, "evm.invalid_hex"],
  ["server", 500, "internal"],
  ["plain", 503, "upstream_unavailable"],
] as const) {
  const r = await call({ fail });
  check(`upstream ${fail} -> ${status} ${code}`, r.res.status === status && r.json.error.code === code, r.json);
  check(`  charged nothing, balance back to ${balance}`, r.h("x-credits-used") === "0" && r.h("x-credits-remaining") === cr(balance), [r.h("x-credits-used"), r.h("x-credits-remaining")]);
  check("  error has feedback_url and request_id", !!r.json.error.feedback_url && r.json.error.request_id === r.rid);
}
{
  const r = await call({ fail: "hang" });
  check("upstream timeout -> 503 and released", r.res.status === 503 && r.json.error.code === "upstream_unavailable" && r.h("x-credits-used") === "0", r.json);
}

// 4. versions
{
  const none = await call({}, { headers: { "fnchain-version": "9" } });
  check("unknown version -> 404 api_version_not_found", none.res.status === 404 && none.json.error.code === "api_version_not_found", none.json);
  const bad = await call({}, { headers: { "fnchain-version": "abc" } });
  check("bad header -> 400 invalid_version", bad.res.status === 400 && bad.json.error.code === "invalid_version", bad.json);
  if (deprecated) {
    const d = await call({ v: "old" }, { headers: { "fnchain-version": String(deprecated.major) } });
    check("pinned deprecated major still served", d.res.status === 200 && (d.h("x-api-version") ?? "").includes(`@${deprecated.major}`), d.json);
    check("Deprecation and Sunset headers", !!d.h("deprecation") && (deprecated.sunset_at ? !!d.h("sunset") : true), [d.h("deprecation"), d.h("sunset")]);
    check("deprecated major priced by its own tier", d.h("x-credits-used") === cr(price(deprecated.credit_tier)), d.h("x-credits-used"));
    balance -= price(deprecated.credit_tier);
  }
}

// 5. account state and raw events (queue batches within a second)
await Bun.sleep(2500);
{
  const seen = await peek();
  // The peek call's own event is written after it answers.
  const peekId = authed.pop();
  // The peek call itself holds its price while it reads the state.
  check("balance matches what was charged", seen.state.balance === balance - cost, [seen.state.balance, balance - cost]);
  check("no reservation left open", seen.state.reservations === 1 /* the peek call itself */, seen.state);
  const ids = seen.events.map((e) => e.event_id as string);
  const missing = authed.filter((id) => !ids.includes(id));
  const dupes = ids.filter((id, i) => ids.indexOf(id) !== i);
  check(`one raw event per authenticated request (${authed.length} calls)`, missing.length === 0 && dupes.length === 0, { missing, dupes });
  const ev = seen.events.find((e) => e.event_id === first.rid);
  check("event for the success", !!ev && ev.status === 200 && ev.api_id === api.id && ev.mode === "test" && ev.account_id === ACCOUNT_ID && ev.channel === "http", ev);
  const failed = seen.events.find((e) => e.error_code === "evm.invalid_hex");
  check("event for the failed call carries its code", !!failed && failed.status === 400, failed);
  const noAuth = seen.events.filter((e) => !e.account_id);
  check("no event without an account", noAuth.length === 0);
  balance -= cost; // the peek call
  authed.push(peekId ?? "");
}

// 6. out of credits -> 402 with pay_url, nothing charged
{
  let r = await call({ n: 0 });
  let n = 0;
  while (r.res.status === 200 && n++ < 200) r = await call({ n });
  check("exhausted balance -> 402 insufficient_credits", r.res.status === 402 && r.json.error.code === "insufficient_credits", r.json);
  check("402 carries pay_url", typeof r.json.error.pay_url === "string");
  check("402 charged nothing", r.h("x-credits-used") === "0");
  const live = await call({ live: true }, { key: LIVE_KEY });
  check("live key has its own balance", live.res.status === 200, live.json);
}

// 7. feedback: one report per request, from the response's own URL
{
  const ok = await call({ fb: 1 }, { key: LIVE_KEY });
  const url = ok.h("x-feedback-url") ?? "";
  const body = { kind: "wrong_result", message: "Expected 2, got 3.", expected: "2", agent: "smoke/1" };
  const post = (u: string, b: unknown) => fetch(u, { method: "POST", headers: { "content-type": "application/json" }, body: JSON.stringify(b) });
  const secret = await post(url, { kind: "bug", message: `my key is ${LIVE_KEY}` });
  check("secret in report -> 400 feedback.secret_detected", secret.status === 400 && (await secret.json()).error.code === "feedback.secret_detected");
  const bad = await post(url, { kind: "nope", message: "x" });
  check("bad kind -> 400 invalid_input", bad.status === 400 && (await bad.json()).error.code === "invalid_input");
  const first1 = await post(url, body);
  const created = await first1.json();
  check("feedback POST -> 201 {id}", first1.status === 201 && typeof created.id === "string", created);
  const second = await post(url, body);
  check("second POST -> 409 feedback.already_submitted", second.status === 409 && (await second.json()).error.code === "feedback.already_submitted");
  const forged = await post(`${url.slice(0, -4)}AAAA`, body);
  check("forged token -> 401 feedback.invalid_token", forged.status === 401 && (await forged.json()).error.code === "feedback.invalid_token");
  const noSession = await fetch(`${GATEWAY}/v1/feedback`);
  check("GET /v1/feedback without session -> 401", noSession.status === 401);
  const list = await fetch(`${GATEWAY}/v1/feedback`, { headers: { authorization: `Bearer ${sessionToken(SESSION_EXP)}` } });
  const reports = (await list.json()).reports as Record<string, unknown>[];
  const mine = reports.find((r) => r.request_id === ok.rid);
  check("GET /v1/feedback lists the report", list.status === 200 && mine?.id === created.id && mine?.api_id === api.id && mine?.kind === "wrong_result", reports);
}

console.log(failures === 0 ? "\nall checks passed" : `\n${failures} check(s) failed`);
process.exit(failures === 0 ? 0 : 1);
