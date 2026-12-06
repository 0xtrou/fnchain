import { describe, expect, test } from "bun:test";
import { annual, planById, promotions } from "../lib/config";
import { activePromotion, formatUsd, lastDay, planPerks, planPrice } from "../lib/pricing";

const during = new Date("2026-12-20T12:00:00Z");
const promo = activePromotion(promotions, during)!;

describe("promotion window", () => {
  test("is live between starts_at and ends_at", () => {
    expect(activePromotion(promotions, during)?.id).toBe("year-end-2026");
    expect(activePromotion(promotions, new Date("2026-12-15T00:00:00Z"))).not.toBeNull();
  });
  test("is not live before it starts or at ends_at (exclusive)", () => {
    expect(activePromotion(promotions, new Date("2026-12-14T23:59:59Z"))).toBeNull();
    expect(activePromotion(promotions, new Date("2027-01-06T00:00:00Z"))).toBeNull();
  });
  test("last day is the day before ends_at", () => {
    expect(lastDay(promo).getUTCDate()).toBe(5);
    expect(lastDay(promo).getUTCMonth()).toBe(0);
  });
});

describe("plan prices from config", () => {
  test("yearly promotion replaces the standard annual discount", () => {
    const lite = planPrice(planById("lite"), "year", annual, promo);
    expect(lite.percent_off).toBe(55);
    expect(lite.per_month_cents).toBe(1305); // $13.05 a month
    expect(lite.total_cents).toBe(15660);
    expect(lite.list_cents).toBe(34800);
    expect(lite.promotion_id).toBe("year-end-2026");
  });
  test("monthly promotion applies for its duration", () => {
    const pro = planPrice(planById("pro"), "month", annual, promo);
    expect(pro.percent_off).toBe(35);
    expect(pro.total_cents).toBe(9685);
    expect(pro.discount_months).toBe(3);
  });
  test("standard annual discount without a promotion", () => {
    const max = planPrice(planById("max"), "year", annual, null);
    expect(max.percent_off).toBe(Math.round(annual.discount * 100));
    expect(max.total_cents).toBe(Math.round(59900 * 12 * (1 - annual.discount)));
    expect(max.promotion_id).toBeNull();
  });
  test("monthly list price without a promotion", () => {
    const lite = planPrice(planById("lite"), "month", annual, null);
    expect(lite.total_cents).toBe(2900);
    expect(lite.discount_cents).toBe(0);
    expect(lite.discount_months).toBe(0);
  });
  test("every amount is an integer number of cents", () => {
    for (const id of ["lite", "pro", "max"] as const) {
      for (const billing of ["month", "year"] as const) {
        const p = planPrice(planById(id), billing, annual, promo);
        for (const v of [p.list_cents, p.total_cents, p.discount_cents, p.per_month_cents]) expect(Number.isInteger(v)).toBe(true);
      }
    }
  });
});

describe("yearly perks", () => {
  test("adds a slot and multiplies draws", () => {
    const pro = planById("pro");
    expect(planPerks(pro, "month", annual)).toEqual({ slots: pro.benefit_slots, draws: pro.gacha_pulls_month });
    expect(planPerks(pro, "year", annual)).toEqual({
      slots: pro.benefit_slots + annual.extra_benefit_slots,
      draws: pro.gacha_pulls_month * annual.gacha_pulls_multiplier,
    });
  });
});

test("formatUsd", () => {
  expect(formatUsd(1305)).toBe("$13.05");
  expect(formatUsd(2900, { whole: true })).toBe("$29");
});
