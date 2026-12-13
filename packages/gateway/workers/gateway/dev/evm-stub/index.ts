// Dev only. Stands in for fnchain-evm-chain: `POST /internal/call` with the gateway's
// signature, like every domain Worker (fnchain_shared_edge::serve). The body picks
// what happens, so the gateway's failure paths can be exercised:
//   {"fail": "server"}  → 500 internal, must be released
//   {"fail": "input"}   → 400 evm.invalid_hex, must be released
//   {"fail": "plain"}   → 500 without an error body, becomes upstream_unavailable
//   {"fail": "hang"}    → never answers (the gateway times out)
//   {"peek": "<account>:<mode>"} → balance of that account and the raw events seen
//   anything else       → echoes the input
interface Env {
  INTERNAL_SECRET: string;
  ACCOUNTS: DurableObjectNamespace;
}

const MAX_SKEW_MS = 60_000;

function json(status: number, body: unknown, headers: Record<string, string> = {}): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "content-type": "application/json", ...headers },
  });
}

async function hmacHex(secret: string, data: string): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  const sig = await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(data));
  return [...new Uint8Array(sig)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

async function sha256Hex(data: string): Promise<string> {
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(data));
  return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

/** Same check as fnchain_shared_core::internal::verify: ts, METHOD, path, query, sha256(body). */
async function signedByGateway(req: Request, env: Env): Promise<boolean> {
  const header = req.headers.get("x-fnchain-internal") ?? "";
  const [ts, sig] = header.split(".");
  if (!ts || !sig || !env.INTERNAL_SECRET) return false;
  if (Math.abs(Date.now() - Number(ts)) > MAX_SKEW_MS) return false;
  const url = new URL(req.url);
  const body = await req.clone().text();
  const msg = `${ts}\n${req.method.toUpperCase()}\n${url.pathname}\n${url.search.replace(/^\?/, "")}\n${await sha256Hex(body)}`;
  return (await hmacHex(env.INTERNAL_SECRET, msg)) === sig;
}

function error(status: number, type: string, code: string, message: string): Response {
  return json(status, { error: { type, code, message, fix: "Dev stub.", docs: "", retryable: false } });
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const url = new URL(req.url);
    if (req.method === "GET" && url.pathname === "/health") return json(200, { ok: true, domain: "evm-stub" });
    if (req.method !== "POST" || url.pathname !== "/internal/call") return error(404, "not_found", "route_not_found", "No such route.");
    if (!(await signedByGateway(req, env))) return error(403, "forbidden", "internal_only", "Internal endpoint.");

    const apiId = req.headers.get("x-fnchain-api-id") ?? "";
    const major = req.headers.get("x-fnchain-api-version") ?? "";
    const input = (await req.json().catch(() => ({}))) as Record<string, unknown>;
    console.log(JSON.stringify({ domain: "evm-stub", event: "call", api: apiId, major, request_id: req.headers.get("x-request-id") }));

    switch (input.fail) {
      case "server":
        return error(500, "internal", "internal", "The stub was told to fail.");
      case "input":
        return error(400, "invalid_input", "evm.invalid_hex", "Not valid hex.");
      case "plain":
        return new Response("boom", { status: 500 });
      case "hang":
        await new Promise(() => {});
    }
    if (typeof input.peek === "string") {
      const account = env.ACCOUNTS.get(env.ACCOUNTS.idFromName(input.peek));
      const events = env.ACCOUNTS.get(env.ACCOUNTS.idFromName("events"));
      const state = await (await account.fetch("https://account.internal/state")).json();
      const seen = await (await events.fetch("https://account.internal/events")).json();
      return json(200, { state, ...(seen as object) }, { "x-api-version": `${apiId}@${major}.0.0` });
    }
    return json(200, { echo: input, api: apiId, major: Number(major) }, { "x-api-version": `${apiId}@${major}.0.0` });
  },
};
