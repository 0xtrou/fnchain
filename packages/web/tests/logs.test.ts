import { describe, expect, test } from "bun:test";
import { createMock, MOCK_SESSION } from "../lib/api/mock";
import { activeFilters, DEFAULT_STATE, formatBytes, formatStamp, parseState, rangeLabel, summarize, toQuery, toSearch } from "../lib/logs";

describe("log state in the URL", () => {
  test("defaults give an empty search", () => {
    expect(toSearch(parseState({}))).toBe("");
    expect(parseState({})).toEqual(DEFAULT_STATE);
  });
  test("round trips every filter", () => {
    const s = parseState({ q: "req_1", api: "evm.tx.decode,evm.abi.encode", status: ["4xx", "500"], key: "key_1", channel: "mcp", mode: "live", range: "7d", sort: "latency_ms", dir: "asc" });
    expect(parseState(Object.fromEntries(new URLSearchParams(toSearch(s))))).toEqual(s);
    expect(activeFilters(s)).toBe(7);
  });
  test("drops what it does not know", () => {
    const s = parseState({ status: "9xx,oops,404", channel: "ftp", sort: "password", dir: "up", range: "5y", api: "a b", from: "yesterday" });
    expect(s.status).toEqual(["404"]);
    expect(s.channel).toEqual([]);
    expect(s.api).toEqual([]);
    expect(s.sort).toBe("ts");
    expect(s.dir).toBe("desc");
    expect(s.range).toBeNull();
    expect(s.from).toBeNull();
  });
  test("a preset wins over a custom range", () => {
    const s = parseState({ range: "24h", from: "2026-12-01", to: "2026-12-02" });
    expect(s.range).toBe("24h");
    expect([s.from, s.to]).toEqual([null, null]);
  });
  test("query: presets count back from now, custom dates are UTC days with an inclusive end", () => {
    const now = Date.parse("2026-12-05T12:00:00Z");
    expect(toQuery(parseState({ range: "1h" }), now).from).toBe(now - 3_600_000);
    const q = toQuery(parseState({ from: "2026-12-01", to: "2026-12-02" }), now, "abc");
    expect(q.from).toBe(Date.parse("2026-12-01T00:00:00Z"));
    expect(q.to).toBe(Date.parse("2026-12-03T00:00:00Z"));
    expect(q.cursor).toBe("abc");
  });
  test("labels", () => {
    expect(summarize([])).toBe("");
    expect(summarize(["live", "test"])).toBe("Live, Test");
    expect(summarize(["a", "b", "c"], (v) => v)).toBe("3 selected");
    expect(rangeLabel({ range: "24h", from: null, to: null })).toBe("Last 24 hours");
    expect(rangeLabel({ range: null, from: "2026-12-01", to: "2026-12-05" })).toBe("1 Dec 2026 to 5 Dec 2026");
    expect(formatStamp("2026-12-05T14:03:21.000Z")).toBe("5 Dec, 14:03:21 UTC");
    expect(formatBytes(900)).toBe("900 B");
    expect(formatBytes(41_000)).toBe("40 KB");
  });
});

describe("mock logs", () => {
  const api = createMock({ now: () => new Date("2026-12-20T12:00:00Z") }).backend;
  const T = MOCK_SESSION;
  test("pages by cursor without repeating a row", async () => {
    const a = await api.logs(T, { limit: 40 });
    expect(a.rows).toHaveLength(40);
    expect(a.next_cursor).not.toBeNull();
    const b = await api.logs(T, { limit: 40, cursor: a.next_cursor! });
    const ids = new Set([...a.rows, ...b.rows].map((r) => r.request_id));
    expect(ids.size).toBe(80);
    expect(a.total).toBe(160);
  });
  test("filters and sorts, and facets ignore their own filter", async () => {
    const all = await api.logs(T, {});
    const errors = await api.logs(T, { status: ["4xx"], sort: "latency_ms", dir: "asc", limit: 100 });
    expect(errors.rows.every((r) => r.status >= 400 && r.status < 500)).toBe(true);
    const lat = errors.rows.map((r) => r.latency_ms);
    expect(lat).toEqual([...lat].sort((x, y) => x - y));
    expect(errors.facets.status.map((f) => f.value)).toEqual(all.facets.status.map((f) => f.value));
    expect(errors.facets.api.reduce((n, f) => n + f.count, 0)).toBe(errors.total);
  });
  test("detail has the exchange; unknown ids are 404", async () => {
    const [row] = (await api.logs(T, { limit: 1 })).rows;
    const d = await api.logDetail(T, row!.request_id);
    expect(d.request?.body.text).toContain("chain_id");
    expect(d.response?.headers["x-request-id"]).toBe(row!.request_id);
    expect(Object.keys(d.request!.headers)).not.toContain("authorization");
    expect(await api.logDetail(T, "req_nope").catch((e) => e.status)).toBe(404);
  });
});
