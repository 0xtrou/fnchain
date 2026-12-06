import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import path from "node:path";
import { evmNetworks } from "../lib/networks";

const rs = readFileSync(path.join(import.meta.dir, "../../shared/core/src/networks.rs"), "utf8");

function rustNetworks(): string[] {
  const block = /pub const NETWORKS: \[&str; (\d+)\] = \[([\s\S]*?)\];/.exec(rs);
  if (!block) throw new Error("NETWORKS list not found in networks.rs");
  const names = [...block[2]!.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
  expect(names.length).toBe(Number(block[1]));
  return names;
}

describe("EVM networks on the site", () => {
  test("match packages/shared/core/src/networks.rs exactly", () => {
    const site = evmNetworks.map((n) => `evm:${n.id}`).sort();
    expect(site).toEqual(rustNetworks().filter((n) => n.startsWith("evm:")).sort());
  });
  test("have unique ids and names", () => {
    expect(new Set(evmNetworks.map((n) => n.id)).size).toBe(evmNetworks.length);
    expect(new Set(evmNetworks.map((n) => n.name)).size).toBe(evmNetworks.length);
  });
});
