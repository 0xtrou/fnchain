import { describe, expect, test } from "bun:test";
import { creditString, creditsLabel, formatCredits, toMc, toMcOrNull, usdForMc } from "../lib/credits";
import { plans, tiers, topup } from "../lib/config";
import { decodeCalls } from "../lib/plan-copy";

describe("credits (ADR-029)", () => {
  test("credit strings and whole credits become millicredits", () => {
    expect(toMc("0.001")).toBe(1);
    expect(toMc("0.02")).toBe(20);
    expect(toMc("0.5")).toBe(500);
    expect(toMc("2999.995")).toBe(2_999_995);
    expect(toMc("-1.5")).toBe(-1_500);
    expect(toMc(3000)).toBe(3_000_000);
    expect(toMcOrNull(null)).toBeNull();
    for (const bad of ["", "1.0001", "1e3", ".5", "1,000", "abc"]) expect(() => toMc(bad)).toThrow();
    expect(() => toMc(0.5)).toThrow();
  });

  test("millicredits format with up to three decimals", () => {
    expect(creditString(1)).toBe("0.001");
    expect(creditString(3_000_000)).toBe("3000");
    expect(creditString(-1_500)).toBe("-1.5");
    expect(formatCredits(2_999_995)).toBe("2,999.995");
    expect(formatCredits(100_000_000)).toBe("100,000");
    expect(formatCredits(0)).toBe("0");
    expect(creditsLabel(1_000)).toBe("1 credit");
    expect(creditsLabel(5)).toBe("0.005 credits");
  });

  test("USD for credits is exact", () => {
    expect(usdForMc(1, 1)).toBe("$0.00001");
    expect(usdForMc(500, 1)).toBe("$0.005");
    expect(usdForMc(1_000, 1)).toBe("$0.01");
    expect(usdForMc(3_000_000, 1)).toBe("$30.00");
  });

  test("config is in credits: plans, tiers and top-ups", () => {
    expect(plans.map((p) => p.credits_month)).toEqual([3_000, 20_000, 100_000]);
    expect(tiers.find((t) => t.id === "instant")?.credits).toBe("0.001");
    expect(tiers.find((t) => t.id === "container")?.credits).toBe("0.5");
    expect(topup.min_credits).toBe(1_000);
    expect(topup.usd_cents_per_thousand_credits).toBe(1_200);
    // The economics did not change: LITE still covers 3M instant calls.
    expect(decodeCalls(plans[0]!)).toBe("3M");
  });
});
