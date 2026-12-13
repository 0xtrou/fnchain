// Dev only. Stands in for fnchain-gateway-gateway so the MCP server's `invoke` can be
// proven without the whole billing stack. It checks the internal signature like
// the real gateway (the channel header only counts when signed) and answers with
// the headers a real call carries. Payload switches:
//   {"fail": "credits"} -> 402 insufficient_credits with a pay_url
//   {"fail": "input"}   -> 400 evm.invalid_hex
// Never deployed.
interface Env {
  INTERNAL_SECRET: string;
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

/** Same string as fnchain_shared_core::internal: ts, METHOD, path, query, sha256(body). */
async function signed(req: Request, env: Env): Promise<boolean> {
  const [ts, sig] = (req.headers.get("x-fnchain-internal") ?? "").split(".");
  if (!ts || !sig || Math.abs(Date.now() - Number(ts)) > 60_000) return false;
  const url = new URL(req.url);
  const body = await req.clone().text();
  const msg = `${ts}\n${req.method.toUpperCase()}\n${url.pathname}\n${url.search.replace(/^\?/, "")}\n${await sha256Hex(body)}`;
  return (await hmacHex(env.INTERNAL_SECRET, msg)) === sig;
}

export default {
  async fetch(req: Request, env: Env): Promise<Response> {
    const url = new URL(req.url);
    const requestId = req.headers.get("x-request-id") ?? "req_none";
    const feedback = `http://127.0.0.1:8787/v1/feedback/fb.stub.${requestId}`;
    const bearer = (req.headers.get("authorization") ?? "").replace(/^bearer /i, "");
    const headers = { "x-request-id": requestId, "x-feedback-url": feedback };
    if (!bearer) {
      return Response.json({ error: { type: "unauthorized", code: "missing_key", message: "No key." } }, { status: 401, headers });
    }
    const body = (await req.json().catch(() => ({}))) as Record<string, unknown>;
    console.log(JSON.stringify({ domain: "gateway-stub", path: url.pathname, request_id: requestId }));
    if (body.fail === "credits") {
      return Response.json(
        { error: { type: "insufficient_credits", code: "insufficient_credits", message: "Not enough credits.", fix: "Open pay_url.", pay_url: "http://127.0.0.1:3000/pay/x", feedback_url: feedback } },
        { status: 402, headers: { ...headers, "x-credits-used": "0", "x-credits-remaining": "0" } },
      );
    }
    if (body.fail === "input") {
      return Response.json({ error: { type: "invalid_input", code: "evm.invalid_hex", message: "Not valid hex.", fix: "Send 0x hex.", feedback_url: feedback } }, { status: 400, headers });
    }
    return Response.json(
      {
        summary: "Stub decoded the transaction",
        seen: {
          method: req.method,
          path: url.pathname,
          channel: (await signed(req, env)) ? req.headers.get("x-fnchain-channel") : null,
          signed: await signed(req, env),
          version: req.headers.get("fnchain-version"),
          credential: bearer.slice(0, 5),
          payload: body,
        },
      },
      { headers: { ...headers, "x-api-version": "evm.tx.decode@1.0.0", "x-credits-used": "0.001", "x-credits-remaining": "0.099" } },
    );
  },
};
