// The real commands, run in-process against a fake server and an in-memory credential store.
import { describe, expect, test } from "bun:test";
import { Readable } from "node:stream";
import { EXIT } from "../src/errors";
import { VERSION } from "../src/version";
import { HOST, apiError, cli, json, server, signedIn } from "./helpers";

const ESC = "\x1b";
const OPENAPI = {
  paths: {
    "/v1/evm/tx/decode": { post: { "x-api-id": "evm.tx.decode", summary: "Decode", "x-credits": "1", "x-credit-tier": "instant", "x-versions": [{ major: 1, version: "1.0.0", status: "live", input_schema: { properties: { raw: { type: "string", description: "Raw tx" } }, required: ["raw"] }, output_schema: {} }] } },
  },
};
const approval = (status: string, over: Record<string, unknown> = {}) => ({
  approval: { id: "apr_1", action: "keys.create", summary: "Create test key “bot”", payload: { name: "bot", mode: "test" }, status, connection: { id: "con_1", name: "Fnchain CLI" }, created_at: "2026-12-06T00:00:00Z", expires_at: new Date(Date.now() + 600_000).toISOString(), decided_at: null, used_at: null, url: "https://evil.invalid/phish", ...over },
});

describe("basics", () => {
  test("--version", async () => {
    expect((await cli(["--version"])).out).toBe(VERSION);
    expect(JSON.parse((await cli(["--version", "--json"])).out).version).toBe(VERSION);
  });
  test("bare fnchain shows the information panel, plain when piped", async () => {
    const r = await cli([]);
    expect(r.code).toBe(0);
    expect(r.out).toContain("Fnchain CLI");
    expect(r.out).toContain("Signed in");
    expect(r.out).not.toContain(ESC);
    const colour = await cli([], { isTTY: true, env: { COLORTERM: "truecolor", COLUMNS: "120" } });
    expect(colour.out).toContain(ESC);
    expect(colour.out).toContain("▀");
    const broken = { name: "Secret Service", get: () => { throw new Error("no dbus"); }, set: () => {}, delete: () => false };
    const noStore = await cli([], { store: () => broken });
    expect(noStore.code).toBe(0);
    expect(noStore.out).toContain("no credential store");
    expect(noStore.out).not.toContain("Secret Service");
    const noStoreJson = await cli(["--json"], { store: () => broken });
    expect(JSON.parse(noStoreJson.out).credential_store).toBeNull();
  });
  test("help, group help and command help", async () => {
    expect((await cli(["--help"])).out).toContain("Commands");
    expect((await cli(["keys"])).out).toContain("keys create");
    const h = await cli(["keys", "create", "--help"]);
    expect(h.out).toContain("--approval");
    expect(h.code).toBe(0);
  });
  test("a typo suggests the command and exits 2", async () => {
    const r = await cli(["kyes", "list"]);
    expect(r.code).toBe(EXIT.invalidInput);
    expect(r.err).toContain("Did you mean fnchain keys list?");
  });
  test("--json errors are the platform shape on stdout", async () => {
    const r = await cli(["keys", "list", "--json"]);
    expect(r.code).toBe(EXIT.unauthorized);
    expect(JSON.parse(r.out).error.code).toBe("cli.not_signed_in");
  });
  test("a bad origin is refused before anything runs", async () => {
    const r = await cli(["pricing"], { env: { FNCHAIN_BILLING_ORIGIN: "http://evil.invalid" } });
    expect(r.code).toBe(EXIT.invalidInput);
  });
});

describe("status", () => {
  test("prints the deployment's status page and calls nothing", async () => {
    const env = { FNCHAIN_STATUS_URL: "http://127.0.0.1:3000/status" };
    const r = await cli(["status", "--json"], { env, fetch: () => Promise.reject(new Error("no network")) });
    expect(r.code).toBe(0);
    expect(JSON.parse(r.out)).toEqual({ status_page: "http://127.0.0.1:3000/status" });
  });
  test("no status page configured: null", async () => {
    const r = await cli(["status", "--json"], { fetch: () => Promise.reject(new Error("no network")) });
    expect(r.code).toBe(0);
    expect(JSON.parse(r.out)).toEqual({ status_page: null });
  });
});

describe("auth status", () => {
  test("not signed in: panel and exit 3", async () => {
    const r = await cli(["auth", "status"]);
    expect(r.code).toBe(EXIT.unauthorized);
    expect(r.out).toContain("Signed in");
    expect(r.err).toBe("");
  });
  test("a keyring that cannot be read is shown, not thrown", async () => {
    const broken = { name: "Secret Service", get: () => { throw new Error("no dbus"); }, set: () => {}, delete: () => false };
    const r = await cli(["auth", "status"], { store: () => broken });
    expect(r.code).toBe(EXIT.unauthorized);
    expect(r.out).toContain("not available");
  });
  test("signed in: account, scopes, plan; never the token", async () => {
    const s = server({
      [`GET ${HOST.auth}/v1/me`]: () => json({ account: { id: "acc_1", email: "dev@mail.localhost", name: null, created_at: "2026-01-01T00:00:00Z" }, auth: { via: "cli", connection_id: "con_1", scopes: ["apis", "usage", "console"], expires_at: new Date(Date.now() + 3_000_000).toISOString() } }),
      [`GET ${HOST.billing}/v1/billing`]: () => json({ subscription: { plan_id: "pro", billing: "month", status: "active", period_end: "2027-01-01T00:00:00Z", cancel_at_period_end: false }, balance: { total: "12000" } }),
    });
    const r = await cli(["auth", "status", "--json"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(0);
    const d = JSON.parse(r.out);
    expect(d.account.email).toBe("dev@mail.localhost");
    expect(d.plan.id).toBe("pro");
    expect(r.out).not.toContain("fnchaino_");
    expect(r.out).not.toContain("fnchainr_");
  });
});

describe("approvals", () => {
  const filed: unknown[] = [];
  const flow = (final: string) => {
    let polls = 0;
    return server({
      [`POST ${HOST.auth}/v1/approvals`]: (r) => {
        filed.push(JSON.parse(r.body!));
        return json(approval("pending"), 201);
      },
      [`GET ${HOST.auth}/v1/approvals/apr_1`]: () => json(approval(polls++ < 2 ? "pending" : final)),
      [`POST ${HOST.auth}/v1/keys`]: (r) => (r.headers.get("fnchain-approval") === "apr_1" ? json({ key: { id: "key_1", name: "bot", prefix: "sk_test_ab", mode: "test", created_at: "", last_used_at: null, revoked_at: null }, secret: "sk_test_secret" }, 201) : apiError(403, "identity.approval_required")),
      [`DELETE ${HOST.auth}/v1/approvals/apr_1`]: () => json(approval("cancelled")),
    });
  };
  test("files the exact change, links the configured website, waits, then calls once with the header", async () => {
    const s = flow("approved");
    const opened: string[] = [];
    const r = await cli(["keys", "create", "bot", "--quiet"], { fetch: s.fetch, store: () => signedIn(), isTTY: true, open: (u) => (opened.push(u), true) });
    expect(r.code).toBe(0);
    expect(r.out).toBe("sk_test_secret");
    expect(filed.at(-1)).toEqual({ action: "keys.create", payload: { name: "bot", mode: "test" } });
    expect(opened).toEqual(["http://127.0.0.1:3000/app/approvals/apr_1"]);
    expect(s.seen.filter((x) => x.url.pathname === "/v1/keys")).toHaveLength(1);
  });
  test("denied exits 6 and changes nothing", async () => {
    const s = flow("denied");
    const r = await cli(["keys", "create", "bot"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(EXIT.approval);
    expect(r.err).toContain("denied");
    expect(s.seen.some((x) => x.url.pathname === "/v1/keys")).toBe(false);
  });
  test("--no-wait prints how to finish later; --approval finishes it", async () => {
    const s = flow("approved");
    const r = await cli(["keys", "create", "bot", "--no-wait", "--json"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(EXIT.approval);
    expect(JSON.parse(r.out).error.approval.id).toBe("apr_1");
    const done = await cli(["keys", "create", "bot", "--approval", "apr_1", "--json"], { fetch: s.fetch, store: () => signedIn() });
    expect(JSON.parse(done.out).secret).toBe("sk_test_secret");
  });
  test("Ctrl-C cancels the pending request", async () => {
    const s = flow("approved");
    let fire: (() => void) | null = null;
    const r = cli(["keys", "create", "bot"], {
      fetch: s.fetch,
      store: () => signedIn(),
      onSignal: (fn) => ((fire = fn), () => undefined),
      sleep: async () => {
        fire?.();
        await new Promise(() => undefined);
      },
    });
    const exits: number[] = [];
    const exit = process.exit;
    process.exit = ((c: number) => void exits.push(c)) as typeof process.exit;
    await new Promise((res) => setTimeout(res, 50));
    process.exit = exit;
    expect(exits).toEqual([130]);
    expect(s.seen.some((x) => x.method === "DELETE")).toBe(true);
    void r;
  });
});

describe("discovery and calls", () => {
  const gateway = (handler: (body: unknown, n: number) => Response) => {
    let n = 0;
    return server({
      [`GET ${HOST.site}/openapi.json`]: () => json(OPENAPI),
      [`POST ${HOST.api}/v1/evm/tx/decode`]: (r) => handler(JSON.parse(r.body!), n++),
    });
  };
  test("describe shows fields and price", async () => {
    const r = await cli(["describe", "evm.tx.decode"], { fetch: gateway(() => json({})).fetch });
    expect(r.out).toContain("POST /v1/evm/tx/decode");
    expect(r.out).toContain("raw");
    expect((await cli(["describe", "nope.api"], { fetch: gateway(() => json({})).fetch })).code).toBe(EXIT.invalidInput);
  });
  test("describe and call recognize free local tools", async () => {
    const localHit = {
      id: "evm.create2.salt",
      kind: "local",
      chain: "evm",
      status: "local",
      summary: "CREATE2 salt (leading zeros, vanity)",
      docs: "/docs/api/evm.create2.salt",
      command: "fnchain salt create2",
      score: 10,
      matched: ["evm", "create2", "salt"],
    };
    const s = server({
      [`GET ${HOST.site}/openapi.json`]: () => json(OPENAPI),
      [`GET ${HOST.api}/v1/search`]: () => json({ query: "evm.create2.salt", total: 1, offset: 0, limit: 20, next_offset: null, results: [localHit] }),
    });
    const r = await cli(["describe", "evm.create2.salt"], { fetch: s.fetch });
    expect(r.code).toBe(0);
    expect(r.out).toContain("fnchain salt create2");
    expect(r.out).toContain("0 (runs locally in this CLI)");
    const j = await cli(["describe", "evm.create2.salt", "--json"], { fetch: s.fetch });
    expect(j.code).toBe(0);
    expect(JSON.parse(j.out)).toMatchObject({ id: "evm.create2.salt", kind: "local", command: "fnchain salt create2", credits: "0" });
    const c = await cli(["call", "evm.create2.salt", "--data", "{}"], { fetch: s.fetch });
    expect(c.code).toBe(EXIT.invalidInput);
    expect(c.err).toContain("runs locally in this CLI");
    expect(c.err).toContain("fnchain salt create2 --help");
  });
  test("call prints the output unchanged and the cost on stderr", async () => {
    const s = gateway(() => json({ to: "0xabc", note: "keep\u001b" }, 200, { "X-Request-Id": "req_1", "X-Credits-Used": "1" }));
    const r = await cli(["call", "evm.tx.decode", "--data", '{"raw":"0x01"}'], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "sk_test_k" } });
    expect(r.code).toBe(0);
    expect(JSON.parse(r.out)).toEqual({ to: "0xabc", note: "keep\u001b" });
    expect(r.err).toContain("req_1");
    expect(s.seen.at(-1)!.headers.get("authorization")).toBe("Bearer sk_test_k");
  });
  test("call --raw streams the body chunk by chunk", async () => {
    const body = new ReadableStream({ start(c) { c.enqueue(new TextEncoder().encode('{"a":')); c.enqueue(new TextEncoder().encode("1}")); c.close(); } });
    const s = server({ [`GET ${HOST.site}/openapi.json`]: () => json(OPENAPI), [`POST ${HOST.api}/v1/evm/tx/decode`]: () => new Response(body, { status: 200 }) });
    const r = await cli(["call", "evm.tx.decode", "-d", "{}", "--raw"], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "k" } });
    expect(r.stdout).toEqual(['{"a":', "1}"]);
  });
  test("call reads stdin with --file -", async () => {
    const s = gateway((b) => json({ echo: b }));
    const r = await cli(["call", "evm.tx.decode", "--file", "-"], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "k" }, stdin: '{"raw":"0x02"}' });
    expect(JSON.parse(r.out)).toEqual({ echo: { raw: "0x02" } });
  });
  test("--batch streams one result per line, waits out 429, keeps going after a bad line", async () => {
    const s = gateway((b, n) => (n === 0 ? new Response("{}", { status: 429, headers: { "Retry-After": "1" } }) : json({ echo: b }, 200, { "X-Credits-Used": "2" })));
    const input = Readable.from(['{"raw":"a"}\n', "not json\n", "\n", '{"raw":"b"}\n']);
    const r = await cli(["call", "evm.tx.decode", "--batch", "-", "--ordered", "--concurrency", "2"], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "k" }, stdin: input });
    const rows = r.out.split("\n").map((l) => JSON.parse(l));
    expect(rows.map((x) => [x.line, x.ok])).toEqual([[1, true], [2, false], [4, true]]);
    expect(rows[1].error.code).toBe("cli.invalid_json");
    expect(r.err).toContain("2 ok, 1 failed, 4 credits used");
    expect(r.code).toBe(EXIT.other);
  });
  test("--batch stops sending after a failure every line would hit", async () => {
    const s = gateway(() => apiError(402, "billing.insufficient_credits", "Top up"));
    const lines = Array.from({ length: 20 }, (_, i) => `{"raw":"${i}"}\n`);
    const r = await cli(["call", "evm.tx.decode", "--batch", "-", "--concurrency", "1"], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "k" }, stdin: Readable.from(lines) });
    expect(r.code).toBe(EXIT.insufficientCredits);
    expect(s.seen.filter((x) => x.method === "POST")).toHaveLength(1);
  });
  test("--batch keeps at most --concurrency calls in flight", async () => {
    let inFlight = 0;
    let peak = 0;
    const s = server({
      [`GET ${HOST.site}/openapi.json`]: () => json(OPENAPI),
      [`POST ${HOST.api}/v1/evm/tx/decode`]: async () => {
        peak = Math.max(peak, ++inFlight);
        await new Promise((r) => setTimeout(r, 5));
        inFlight--;
        return json({});
      },
    });
    const lines = Array.from({ length: 30 }, () => "{}\n");
    const r = await cli(["call", "evm.tx.decode", "--batch", "-", "--concurrency", "3"], { fetch: s.fetch, env: { FNCHAIN_API_KEY: "k" }, stdin: Readable.from(lines) });
    expect(r.code).toBe(0);
    expect(r.out.split("\n")).toHaveLength(30);
    expect(peak).toBe(3);
  });
  test("one input source at a time", async () => {
    const r = await cli(["call", "evm.tx.decode", "--data", "{}", "--batch", "x"], { fetch: gateway(() => json({})).fetch });
    expect(r.code).toBe(EXIT.invalidInput);
  });
});

describe("streamed logs", () => {
  const row = (i: number, ts: string) => ({ request_id: `req_${i}`, ts, mode: "live", method: "POST", path: "/v1/x", api_id: "evm.tx.decode", api_version: 1, key_id: "key_1", status: 200, error_code: null, credits: "1", latency_ms: 5, channel: "http", has_exchange: true });
  test("logs list --all pages through and prints NDJSON", async () => {
    const s = server({
      [`GET ${HOST.read}/v1/logs`]: (r) => {
        const c = r.url.searchParams.get("cursor");
        expect(r.url.searchParams.get("limit")).toBe("100");
        return json(c ? { rows: [row(3, "2026-12-06T00:00:03Z")], next_cursor: null, total: 3, retention_days: 30 } : { rows: [row(1, "2026-12-06T00:00:01Z"), row(2, "2026-12-06T00:00:02Z")], next_cursor: "c2", total: 3, retention_days: 30 });
      },
    });
    const r = await cli(["logs", "list", "--all", "--json"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.out.split("\n").map((l) => JSON.parse(l).request_id)).toEqual(["req_1", "req_2", "req_3"]);
  });
  test("logs tail prints recent rows oldest first, then only new ones, once each", async () => {
    let poll = 0;
    const s = server({
      [`GET ${HOST.read}/v1/logs`]: (r) => {
        if (!r.url.searchParams.get("from")) return json({ rows: [row(2, "2026-12-06T00:00:02Z"), row(1, "2026-12-06T00:00:01Z")], next_cursor: null, total: 2, retention_days: 30 });
        poll++;
        expect(r.url.searchParams.get("dir")).toBe("asc");
        if (poll === 1) return json({ rows: [row(2, "2026-12-06T00:00:02Z"), row(3, "2026-12-06T00:00:02Z")], next_cursor: null, total: 0, retention_days: 30 });
        if (poll === 2) return apiError(429, "rate_limited");
        return json({ rows: [row(3, "2026-12-06T00:00:02Z"), row(4, "2026-12-06T00:00:05Z")], next_cursor: null, total: 0, retention_days: 30 });
      },
    });
    let fire: (() => void) | null = null;
    let sleeps = 0;
    const exit = process.exit;
    process.exit = (() => undefined) as typeof process.exit;
    const r = await cli(["logs", "tail", "--json", "--lines", "5"], {
      fetch: s.fetch,
      store: () => signedIn(),
      onSignal: (fn) => ((fire = fn), () => undefined),
      sleep: async () => {
        if (++sleeps === 4) fire?.();
      },
    });
    process.exit = exit;
    expect(r.out.split("\n").map((l) => JSON.parse(l).request_id)).toEqual(["req_1", "req_2", "req_3", "req_4"]);
  });
});
