import { expect, test } from "bun:test";
import { failRate, pctChange, splitPeriods, sumDays } from "../lib/usage";
import { safeNext } from "../lib/safe-next";

const day = (i: number, calls: number) => ({ date: `2026-12-${String(i).padStart(2, "0")}`, calls, failed: 1, credits: calls * 2 });

test("splitPeriods takes the latest n days and the n before", () => {
  const days = Array.from({ length: 8 }, (_, i) => day(i + 1, 10));
  const { current, previous } = splitPeriods(days, 3);
  expect(current.map((d) => d.date)).toEqual(["2026-12-06", "2026-12-07", "2026-12-08"]);
  expect(previous.length).toBe(3);
});
test("pctChange", () => {
  expect(pctChange(110, 100)).toBe(10);
  expect(pctChange(50, 100)).toBe(-50);
  expect(pctChange(5, 0)).toBeNull();
});
test("failRate and sumDays", () => {
  const t = sumDays([day(1, 200), day(2, 300)]);
  expect(t.calls).toBe(500);
  expect(failRate(t)).toBe("0.4%");
  expect(failRate({ calls: 0, failed: 0, credits: 0 })).toBe("0%");
});
test("safeNext only allows same-site paths", () => {
  expect(safeNext("/app/billing")).toBe("/app/billing");
  expect(safeNext("https://evil.com")).toBe("/app");
  expect(safeNext("//evil.com")).toBe("/app");
  expect(safeNext(null)).toBe("/app");
});
