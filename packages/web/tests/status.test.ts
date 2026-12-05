import { expect, test } from "bun:test";
import { mockStatus } from "../lib/api/status";
import { type StatusDay, dayTip, dayTone, formatDuration, formatMs, formatPct, headline } from "../lib/status";

const day = (o: Partial<StatusDay>): StatusDay => ({
  date: "2026-12-05", checks: 1440, ok: 1440, slow: 0, down: 0, pct: 100, incidents: 0, p50_ms: 40, p95_ms: 90, ...o,
});

test("percentages never round up to 100 and no data is not uptime", () => {
  expect(formatPct(99.999)).toBe("99.99%");
  expect(formatPct(100)).toBe("100.00%");
  expect(formatPct(null)).toBe("No data");
});

test("day tone and tooltip", () => {
  expect(dayTone(day({ pct: null, checks: 0 }))).toBe("none");
  expect(dayTone(day({}))).toBe("ok");
  expect(dayTone(day({ down: 1, ok: 1439, pct: 99.93 }))).toBe("warn");
  expect(dayTone(day({ down: 3, incidents: 1, pct: 99.79 }))).toBe("bad");
  expect(dayTone(day({ down: 20, pct: 98.6 }))).toBe("bad");
  expect(dayTip(day({ down: 1, pct: 99.93 }))).toBe("5 Dec 2026: 99.93% of 1,440 checks passed, 1 failed check");
  expect(dayTip(day({ pct: null, checks: 0 }))).toBe("5 Dec 2026: no data");
});

test("formatting", () => {
  expect(formatMs(42)).toBe("42 ms");
  expect(formatMs(1650)).toBe("1.6 s");
  expect(formatMs(null)).toBe("–");
  expect(formatDuration(0)).toBe("under a minute");
  expect(formatDuration(75)).toBe("1 h 15 min");
});

test("the mock is labelled and has no data before monitoring started", () => {
  const v = mockStatus(new Date("2026-12-05T12:00:00Z"));
  expect(v.mock).toBe(true);
  expect(v.components).toHaveLength(7);
  for (const c of v.components) {
    expect(c.days).toHaveLength(90);
    expect(c.days[0]?.pct).toBeNull();
    expect(c.days[89]?.date).toBe("2026-12-05");
  }
  expect(headline(v)).toBe("Some systems are degraded");
  expect(headline({ ...v, status: "down", components: v.components.map((c) => (c.id === "api" ? { ...c, status: "down" } : c)) })).toBe("Outage: API");
});
