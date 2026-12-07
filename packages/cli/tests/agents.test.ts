// What an agent running the CLI without a terminal relies on: search through the API, headless auth
// errors with exit 3 and a usable fix, MCP setup per client, and help that lists every command.
import { describe, expect, test } from "bun:test";
import { KeychainError } from "../src/auth/keychain";
import { EXIT } from "../src/errors";
import { HOST, apiError, cli, json, memoryStore, server } from "./helpers";

const broken = () => {
  const s = memoryStore();
  s.get = () => {
    throw new KeychainError("The Secret Service is not available.");
  };
  return s;
};

describe("search", () => {
  const reply = { query: "decode tx", total: 3, offset: 0, limit: 2, next_offset: 2, results: [
    { id: "evm.tx.decode", kind: "api", chain: "evm", status: "stable", summary: "Decode a raw transaction or calldata", docs: "https://snapfzz.com/docs/api/evm.tx.decode", score: 8.1, matched: ["decode", "tx"], endpoint: "POST /v1/evm/tx/decode", credits: "0.001" },
    { id: "evm.tx.batch", kind: "api", chain: "evm", status: "stable", summary: "Batch calls into one transaction", docs: "https://snapfzz.com/docs/api/evm.tx.batch", score: 2, matched: ["tx"], endpoint: "POST /v1/evm/tx/batch" },
  ] };
  test("asks GET /v1/search with no credential and says when there is more", async () => {
    const s = server({ [`GET ${HOST.api}/v1/search`]: () => json(reply) });
    const r = await cli(["search", "decode", "tx", "--limit", "2", "--chain", "ethereum"], { fetch: s.fetch });
    expect(r.code).toBe(0);
    const u = s.seen[0]!.url;
    expect(u.searchParams.get("q")).toBe("decode tx");
    expect(u.searchParams.get("chain")).toBe("ethereum");
    expect(u.searchParams.get("limit")).toBe("2");
    expect(s.seen[0]!.headers.get("authorization")).toBeNull();
    expect(r.out).toContain("evm.tx.decode");
    expect(r.out).toContain("--offset 2");
    const j = await cli(["search", "decode", "tx", "--json"], { fetch: s.fetch });
    expect(JSON.parse(j.out).total).toBe(3);
  });
  test("no match prints the hint and suggestions", async () => {
    const s = server({ [`GET ${HOST.api}/v1/search`]: () => json({ query: "chrat", total: 0, offset: 0, limit: 20, next_offset: null, suggestions: ["chart"], hint: "Nothing matches \"chrat\".", results: [] }) });
    const r = await cli(["search", "chrat"], { fetch: s.fetch });
    expect(r.out).toContain("Nothing matches");
    expect(r.out).toContain("chart");
  });
  test("falls back to the website index when the API has no search yet", async () => {
    const s = server({
      [`GET ${HOST.api}/v1/search`]: () => apiError(404, "route_not_found"),
      [`GET ${HOST.site}/search-index.json`]: () => json([
        { id: "api:evm.tx.decode", section: "EVM API", title: "evm.tx.decode", href: "/docs/api/evm.tx.decode", summary: "Decode", text: "decode tx" },
        { id: "api:solana.tx.decode", section: "Solana API · coming soon", title: "solana.tx.decode", href: "/docs/api/solana.tx.decode", summary: "Decode", text: "decode tx" },
      ]),
    });
    const r = await cli(["search", "decode", "--json"], { fetch: s.fetch });
    const body = JSON.parse(r.out);
    expect(body.results.map((x: { id: string }) => x.id)).toEqual(["evm.tx.decode"]);
  });
});

describe("headless auth", () => {
  const OPENAPI = { paths: { "/v1/evm/tx/decode": { post: { "x-api-id": "evm.tx.decode", summary: "Decode" } } } };
  const site = () => server({ [`GET ${HOST.site}/openapi.json`]: () => json(OPENAPI) }).fetch;
  test("call without a key or sign-in exits 3 and names SNAPFZZ_API_KEY", async () => {
    const r = await cli(["call", "evm.tx.decode", "--data", "{}", "--json"], { fetch: site() });
    expect(r.code).toBe(EXIT.unauthorized);
    expect(JSON.parse(r.out).error.fix).toContain("SNAPFZZ_API_KEY");
  });
  test("a credential store that cannot be read exits 3 with the env vars", async () => {
    const r = await cli(["call", "evm.tx.decode", "--data", "{}", "--json"], { store: broken, fetch: site() });
    expect(r.code).toBe(EXIT.unauthorized);
    const e = JSON.parse(r.out).error;
    expect(e.code).toBe("cli.credential_store");
    expect(e.fix).toContain("SNAPFZZ_API_KEY");
  });
  test("auth login stops before showing a code when the store cannot work", async () => {
    const s = server({ [`POST ${HOST.auth}/oauth/device_authorization`]: () => json({}) });
    const r = await cli(["auth", "login"], { store: broken, fetch: s.fetch });
    expect(r.code).toBe(EXIT.unauthorized);
    expect(s.seen.length).toBe(0);
    expect(r.err).toContain("SNAPFZZ_API_KEY");
  });
});

describe("mcp setup per client", () => {
  test("one client prints its exact command", async () => {
    const r = await cli(["mcp", "request", "claude-code", "--json"]);
    const body = JSON.parse(r.out);
    expect(body.command).toBe("claude mcp add --transport http snapfzz http://127.0.0.1:8792/mcp");
    expect(body.server_url).toBe("http://127.0.0.1:8792/mcp");
  });
  test("--with-key prints the API key form", async () => {
    const r = await cli(["mcp", "request", "codex", "--with-key", "--json"]);
    expect(JSON.parse(r.out).command).toContain("--bearer-token-env-var SNAPFZZ_API_KEY");
  });
  test("cursor gets a config file, and no agent lists every client", async () => {
    const one = JSON.parse((await cli(["mcp", "request", "cursor", "--json"])).out);
    expect(one.config).toEqual({ mcpServers: { snapfzz: { url: "http://127.0.0.1:8792/mcp" } } });
    const all = JSON.parse((await cli(["mcp", "request", "--json"])).out);
    expect(all.clients.map((c: { client: string }) => c.client)).toContain("chatgpt");
  });
  test("an unknown client exits 2 and lists the known ones", async () => {
    const r = await cli(["mcp", "request", "nope"]);
    expect(r.code).toBe(EXIT.invalidInput);
    expect(r.err).toContain("claude-code");
  });
});

describe("help", () => {
  test("lists every top-level command and the agent notes", async () => {
    const r = await cli(["--help"]);
    for (const w of ["jobs", "jackpot", "salt", "vanity", "zk", "search", "call"]) expect(r.out).toContain(`  ${w}`);
    expect(r.out).toContain("SNAPFZZ_API_KEY");
  });
  test("a command with subcommands lists them; the approval legend only shows when it applies", async () => {
    expect((await cli(["jackpot", "--help"])).out).toContain("jackpot spin");
    expect((await cli(["jobs", "--help"])).out).not.toContain("needs your approval");
    expect((await cli(["keys", "--help"])).out).toContain("needs your approval");
  });
});
