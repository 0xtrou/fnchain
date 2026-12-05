import { describe, expect, test } from "bun:test";
import { catalogStats, countWord, isLiveId, joinNames } from "../lib/catalog-stats";
import { catalog } from "../lib/config";

describe("catalog stats", () => {
  const s = catalogStats(new Date("2026-12-05T12:00:00Z"));
  test("live plus planned is the whole catalog", () => {
    expect(s.live + s.planned).toBe(catalog.length);
    expect(s.total).toBe(catalog.length);
  });
  test("chain totals add up with the chain-agnostic APIs", () => {
    const chainTotal = s.chains.reduce((n, c) => n + c.total, 0);
    expect(chainTotal + s.multi.live + s.multi.planned).toBe(s.total);
    for (const c of s.chains) expect(c.live + c.planned).toBe(c.total);
  });
  test("live APIs are the ones with a released version", () => {
    expect(s.liveIds.length).toBe(s.live);
    expect(s.liveIds.every((id) => isLiveId(id, new Date("2026-12-05T12:00:00Z")))).toBe(true);
    expect(s.liveIds.every((id) => id.startsWith("evm."))).toBe(true);
  });
  test("nothing is live before the first release date", () => {
    expect(catalogStats(new Date("2026-12-04T00:00:00Z")).live).toBe(0);
  });
  test("a chain is live when it has a live API", () => {
    expect(s.liveChains.map((c) => c.id)).toEqual(["evm"]);
    expect(s.buildingChains.map((c) => c.id)).toEqual(["solana", "ton", "sui", "bitcoin"]);
  });
  test("list helpers", () => {
    expect(joinNames(["EVM"])).toBe("EVM");
    expect(joinNames(["EVM", "Solana"])).toBe("EVM and Solana");
    expect(joinNames(["EVM", "Solana", "TON"])).toBe("EVM, Solana and TON");
    expect(countWord(4)).toBe("four");
    expect(countWord(12)).toBe("12");
  });
});
