import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import path from "node:path";
import mcp from "@snapfzz-api/docs/generated/mcp.json";
import { EXAMPLE_API, MCPFS_REV, MOUNT, mcpfsSteps } from "../lib/mcpfs";
import { MCP_URL } from "../lib/site";

const toolsRs = readFileSync(path.join(import.meta.dir, "../../agents/core/src/tools.rs"), "utf8");
const toolNames = [...toolsRs.matchAll(/pub const [A-Z_]+: &str = "([a-z_]+)";/g)].map((m) => m[1]!);
type Mcp = { resources: { actions: { api_id: string }[] }[] };
const apiIds = (mcp as Mcp).resources.flatMap((r) => r.actions.map((a) => a.api_id));

describe("mcpfs setup", () => {
  const steps = mcpfsSteps();
  const all = steps.map((s) => s.cmd).join("\n");

  test("mounts the public MCP URL and unmounts the same folder", () => {
    expect(MCPFS_REV).toMatch(/^[0-9a-f]{40}$/);
    expect(steps[0]!.cmd).toContain(`--rev ${MCPFS_REV}`);
    expect(all).toContain(`mcpfs-fusefs mount ${MCP_URL} ${MOUNT}`);
    expect(steps.at(-1)!.cmd).toBe(`fusermount3 -u ${MOUNT}`);
  });

  test("uses the key placeholder, never a key", () => {
    expect(all).toContain('export MCPFS_BEARER_TOKEN="$SNAPFZZ_API_KEY"');
    expect(all).not.toMatch(/snapfzz_(live|test)_[A-Za-z0-9]/);
  });

  test("names real tools and a live API", () => {
    const used = [...all.matchAll(/\/tools\/([a-z_]+)/g)].map((m) => m[1]!);
    expect(used.length).toBeGreaterThan(0);
    for (const t of used) expect(toolNames).toContain(t);
    expect(apiIds).toContain(EXAMPLE_API);
    expect(all).toContain(`resources/snapfzz/api/${EXAMPLE_API}`);
  });

  test("one command per block, each with a label", () => {
    const labels = new Set(steps.map((s) => s.label));
    expect(labels.size).toBe(steps.length);
    for (const s of steps) expect(s.cmd.trim()).not.toBe("");
  });
});
