// The CLI itself against the running local stack: real Workers, real fetch, the commands as a person
// runs them. Sign-in is done here the way the website does it (magic link, consent), then the CLI gets
// the token through FNCHAIN_TOKEN.
//
//   bun run dev:stack --detach && bun run --filter @fnchain/cli test:e2e
import { describe, expect, test } from "bun:test";
import { createHash, randomBytes } from "node:crypto";
import { join } from "node:path";
import { Readable } from "node:stream";
import { run } from "../src/main";

const AUTH = "http://127.0.0.1:8788";
const PORTS = { identity: 8788, billing: 8789, usage: 8790, gateway: 8787, evm: 8793 } as const;
type Name = keyof typeof PORTS;

async function isUp(port: number): Promise<boolean> {
  try {
    await fetch(`http://127.0.0.1:${port}/health`, { signal: AbortSignal.timeout(1500) });
    return true;
  } catch {
    return false;
  }
}
const up = Object.fromEntries(await Promise.all(Object.entries(PORTS).map(async ([n, p]) => [n, await isUp(p)]))) as Record<Name, boolean>;
const step = (name: string, needs: Name[], fn: () => Promise<void>) => {
  const missing = needs.filter((n) => !up[n]);
  if (missing.length) test.skip(`${name} (waits on: ${missing.join(", ")})`, fn);
  else test(name, fn, 60_000);
};

// The public API list, served the way the website serves it.
const site = Bun.serve({
  port: 0,
  hostname: "127.0.0.1",
  fetch: (req) => (new URL(req.url).pathname === "/openapi.json" ? new Response(Bun.file(join(import.meta.dir, "../../docs/generated/openapi.json"))) : new Response("[]", { headers: { "Content-Type": "application/json" } })),
});

async function post(path: string, body: unknown, token?: string): Promise<any> {
  const r = await fetch(`${AUTH}${path}`, { method: "POST", headers: { "Content-Type": "application/json", ...(token ? { Authorization: `Bearer ${token}` } : {}) }, body: JSON.stringify(body) });
  return r.json();
}

async function session(): Promise<string> {
  const email = `cli-e2e-${Date.now()}-${randomBytes(3).toString("hex")}@mail.localhost`;
  const browser = randomBytes(32).toString("base64url");
  const link = await post("/v1/auth/magic-link", { email, next: "/app", browser, turnstile: "dev" });
  const token = new URL(link.dev_link).searchParams.get("token");
  return (await post("/v1/auth/verify", { token, browser })).session_token;
}

async function cliToken(sess: string): Promise<string> {
  const verifier = randomBytes(32).toString("base64url");
  const params = { client_id: "fnchain-cli", redirect_uri: "http://127.0.0.1:53682/callback", scope: "apis usage console", state: "st", code_challenge: createHash("sha256").update(verifier).digest("base64url"), code_challenge_method: "S256", response_type: "code" };
  const allow = await post("/v1/oauth/authorize", { ...params, decision: "allow" }, sess);
  const code = new URL(allow.redirect_url).searchParams.get("code") ?? "";
  const r = await fetch(`${AUTH}/oauth/token`, { method: "POST", headers: { "Content-Type": "application/x-www-form-urlencoded" }, body: new URLSearchParams({ grant_type: "authorization_code", code, redirect_uri: params.redirect_uri, client_id: "fnchain-cli", code_verifier: verifier }) });
  return ((await r.json()) as { access_token: string }).access_token;
}

async function fnchain(argv: string[], env: Record<string, string>, stdin = "") {
  const out: string[] = [];
  const err: string[] = [];
  const code = await run(argv, {
    env: { FNCHAIN_ENV: "local", FNCHAIN_NO_CACHE: "1", FNCHAIN_SITE_ORIGIN: site.url.origin, ...env },
    out: (s) => out.push(s),
    err: (s) => err.push(s),
    isTTY: false,
    store: () => ({ name: "none", get: () => null, set: () => {}, delete: () => false }),
    open: () => false,
    stdin: Readable.from([stdin]),
  });
  return { code, out: out.join("\n"), err: err.join("\n") };
}

describe("fnchain CLI on the local stack", () => {
  let sess = "";
  let env: Record<string, string> = {};
  let key = "";

  step("sign in and see the account", ["identity", "billing"], async () => {
    sess = await session();
    env = { FNCHAIN_TOKEN: await cliToken(sess) };
    const r = await fnchain(["auth", "status", "--json"], env);
    expect({ code: r.code, out: r.code ? r.out : "" }).toEqual({ code: 0, out: "" });
    const d = JSON.parse(r.out);
    expect(d.auth.via).toBe("cli");
    expect(d.auth.scopes).toContain("console");
    expect(r.out).not.toContain(env.FNCHAIN_TOKEN!);
  });

  step("reads: keys, connected apps, usage, logs, billing, approvals", ["identity", "usage", "billing"], async () => {
    for (const argv of [["keys", "list"], ["mcp", "list"], ["usage"], ["logs", "list"], ["billing", "status"], ["approvals", "list"], ["account", "show"]]) {
      const r = await fnchain([...argv, "--json"], env);
      expect({ argv, code: r.code, err: r.err }).toEqual({ argv, code: 0, err: "" });
      JSON.parse(r.out);
    }
    const all = await fnchain(["logs", "list", "--all", "--json"], env);
    expect(all.code).toBe(0);
  });

  step("a key needs an approval: --no-wait, approve on the website, finish with --approval", ["identity"], async () => {
    const asked = await fnchain(["keys", "create", "e2e bot", "--no-wait", "--json"], env);
    expect(asked.code).toBe(6);
    const id = JSON.parse(asked.out).error.approval.id as string;
    expect(asked.err).toContain(`/app/approvals/${id}`);
    const approved = await post(`/v1/approvals/${id}/approve`, {}, sess);
    expect(approved.approval.status).toBe("approved");
    const made = await fnchain(["keys", "create", "e2e bot", "--approval", id, "--json"], env);
    expect(made.code).toBe(0);
    key = JSON.parse(made.out).secret;
    expect(key.startsWith("fnchain_test_")).toBe(true);
    const again = await fnchain(["keys", "create", "e2e bot", "--approval", id, "--json"], env);
    expect(again.code).toBe(6);
  });

  step("pricing is public", ["billing"], async () => {
    const r = await fnchain(["pricing", "--json"], {});
    expect(r.code).toBe(0);
    expect(JSON.parse(r.out).plans).toHaveLength(3);
  });

  step("call and --batch through the gateway with the new key", ["gateway", "evm", "identity"], async () => {
    const input = { model: "constant_product", amount_in: "1000", reserve_in: "10000", reserve_out: "10000" };
    const one = await fnchain(["call", "evm.amm.quote", "--data", JSON.stringify(input)], { FNCHAIN_API_KEY: key });
    expect({ code: one.code, err: one.code ? one.err : "" }).toEqual({ code: 0, err: "" });
    const lines = [input, { ...input, amount_in: "2000" }, "bad"].map((x) => (typeof x === "string" ? x : JSON.stringify(x))).join("\n");
    const many = await fnchain(["call", "evm.amm.quote", "--batch", "-", "--ordered"], { FNCHAIN_API_KEY: key }, lines);
    const rows = many.out.split("\n").map((l) => JSON.parse(l));
    expect(rows.map((x) => x.ok)).toEqual([true, true, false]);
    expect(many.code).toBe(1);
  });
});
