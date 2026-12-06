import { describe, expect, test } from "bun:test";
import { type Lock, type Surface, bump, forZero, needed, next, packageNeed, problems } from "../src/lock";
import { render } from "../scripts/docs";
import { current, released } from "../scripts/lock";
import { entry, levelOf, parseLog } from "../scripts/release";
import { check } from "../scripts/scope";

const base: Surface = {
  version: "1.0.0",
  sensitivity: "read",
  args: [{ name: "id", required: true, variadic: false }],
  flags: [{ name: "mode", type: "string", required: false, short: "m", values: ["live", "test"] }],
};
const lock = (pkg: string, commands: Record<string, Surface>): Lock => ({ package: pkg, commands });

describe("command surface rules", () => {
  test("additions are minor, removals and narrowing are major", () => {
    expect(needed(base, { ...base, flags: [...base.flags, { name: "all", type: "boolean", required: false, short: null, values: null }] }).level).toBe("minor");
    expect(needed(base, { ...base, flags: [] }).level).toBe("major");
    expect(needed(base, { ...base, flags: [{ ...base.flags[0]!, values: ["live"] }] }).level).toBe("major");
    expect(needed(base, { ...base, flags: [{ ...base.flags[0]!, values: ["live", "test", "sandbox"] }] }).level).toBe("minor");
    expect(needed(base, { ...base, flags: [{ ...base.flags[0]!, type: "number" }] }).level).toBe("major");
    expect(needed(base, { ...base, flags: [{ ...base.flags[0]!, short: null }] }).level).toBe("major");
    expect(needed(base, { ...base, args: [] }).level).toBe("major");
    expect(needed(base, { ...base, args: [...base.args, { name: "more", required: false, variadic: true }] }).level).toBe("minor");
    expect(needed(base, { ...base, args: [...base.args, { name: "more", required: true, variadic: false }] }).level).toBe("major");
    expect(needed(base, { ...base, sensitivity: "approval" }).level).toBe("major");
    expect(needed(base, { ...base, version: "1.0.1" }).level).toBe("none");
  });
  test("a changed command must bump its own version", () => {
    const old = lock("0.1.0", { a: base });
    expect(problems(old, lock("0.1.0", { a: { ...base, flags: [] } }))[0]).toContain("needs a major bump");
    expect(problems(old, lock("0.1.0", { a: { ...base, flags: [], version: "2.0.0" } }))).toEqual([]);
    expect(problems(old, lock("0.1.0", { a: { ...base, version: "0.9.0" } }))[0]).toContain("went back");
  });
  test("the package bump follows the largest change, one step lower in 0.x", () => {
    expect(packageNeed(lock("0.1.0", { a: base }), lock("0.1.0", {})).level).toBe("minor");
    expect(packageNeed(lock("1.2.0", { a: base }), lock("1.2.0", {})).level).toBe("major");
    expect(packageNeed(lock("1.2.0", { a: base }), lock("1.2.0", { a: base, b: base })).level).toBe("minor");
    expect(packageNeed(lock("1.2.0", { a: base }), lock("1.2.0", { a: base })).level).toBe("none");
  });
  test("version arithmetic", () => {
    expect(bump("1.2.3", "2.0.0")).toBe("major");
    expect(bump("1.2.3", "1.2.4")).toBe("patch");
    expect(bump("1.2.3", "1.1.9")).toBeNull();
    expect(next("0.1.9", "minor")).toBe("0.2.0");
    expect(forZero("0.3.0", "major")).toBe("minor");
    expect(forZero("1.0.0", "major")).toBe("major");
  });
  test("the code matches the released lock and the generated reference", () => {
    expect(problems(released()!, current())).toEqual([]);
    expect(render()).toContain("snapfzz logs tail");
  });
});

describe("release notes from conventional commits", () => {
  const log = ["aaaaaaa1\nfeat(cli): logs tail\n\n\x1e", "bbbbbbb2\nfix(cli): quote names\n\n\x1e", "ccccccc3\nfeat(web): other\n\n\x1e", "ddddddd4\nrefactor(cli)!: drop --foo\n\n\x1e", "eeeeeee5\nfeat(cli): x\n\nBREAKING CHANGE: y\x1e"].join("");
  test("only cli commits count, with breaking marks", () => {
    const c = parseLog(log);
    expect(c.map((x) => [x.type, x.breaking])).toEqual([["feat", false], ["fix", false], ["refactor", true], ["feat", true]]);
    expect(levelOf(c)).toBe("major");
    expect(levelOf(c.slice(0, 2))).toBe("minor");
    expect(levelOf(c.slice(1, 2))).toBe("patch");
  });
  test("changelog entry groups commits", () => {
    const text = entry("0.2.0", "2026-12-06", parseLog(log), ["logs.tail added"]);
    expect(text).toContain("## 0.2.0 (2026-12-06)");
    expect(text).toContain("### Breaking changes");
    expect(text).toContain("- logs tail (aaaaaaa)");
    expect(text).toContain("### Command changes");
  });
});

describe("commit scope guard", () => {
  test("cli changes need the cli scope and their own commit", () => {
    expect(check([{ hash: "a", header: "feat(cli): x", files: ["packages/cli/src/a.ts", "bun.lock"] }])).toEqual([]);
    expect(check([{ hash: "b", header: "feat(web): x", files: ["packages/cli/src/a.ts"] }])[0]).toContain("not scoped cli");
    expect(check([{ hash: "c", header: "feat(cli): x", files: ["packages/cli/a.ts", "packages/web/b.ts"] }])[0]).toContain("mixes");
    expect(check([{ hash: "d", header: "feat(web): x", files: ["packages/web/b.ts"] }])).toEqual([]);
  });
});
