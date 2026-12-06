import { describe, expect, test } from "bun:test";
import { CommandBuilder, Registry, command, parse, signature } from "../src/builder";
import { CliError, EXIT } from "../src/errors";
import { registry } from "../src/registry";

const cmd = command("demo.run", "1.2.3")
  .summary("Demo.")
  .arg("name", "A name.")
  .arg("rest", "More.", { required: false, variadic: true })
  .flag("count", "number", "How many.", { short: "n", default: 1 })
  .flag("mode", "string", "Mode.", { values: ["a", "b"] })
  .flag("dry", "boolean", "Dry run.")
  .handle(async () => undefined);

const fails = (words: string[]) => {
  try {
    parse(cmd, words);
  } catch (e) {
    expect(e).toBeInstanceOf(CliError);
    expect((e as CliError).exit).toBe(EXIT.invalidInput);
    return (e as CliError).message;
  }
  throw new Error("expected a usage error");
};

describe("parse", () => {
  test("arguments, flags, defaults and variadic rest", () => {
    const p = parse(cmd, ["x", "y", "z", "--count", "3", "--mode=b", "--dry"]);
    expect(p.args).toEqual({ name: "x", rest: ["y", "z"] });
    expect(p.flags).toMatchObject({ count: 3, mode: "b", dry: true });
  });
  test("short flags, negation and the -- separator", () => {
    const p = parse(cmd, ["-n", "2", "--no-dry", "--", "--not-a-flag"]);
    expect(p.flags).toMatchObject({ count: 2, dry: false });
    expect(p.args.name).toBe("--not-a-flag");
  });
  test("negative numbers are values, not flags", () => {
    expect(parse(cmd, ["x", "--count", "-5"]).flags.count).toBe(-5);
  });
  test("defaults fill in", () => {
    expect(parse(cmd, ["x"]).flags.count).toBe(1);
  });
  test("mistakes are usage errors", () => {
    expect(fails([])).toContain("Missing <name>");
    expect(fails(["x", "--nope"])).toContain("Unknown flag --nope");
    expect(fails(["x", "--count", "many"])).toContain("must be a number");
    expect(fails(["x", "--mode", "c"])).toContain("one of: a, b");
    expect(fails(["x", "--dry=yes"])).toContain("takes no value");
    expect(fails(["x", "--count"])).toContain("needs a value");
  });
  test("--help skips required checks", () => {
    expect(parse(cmd, ["--help"]).flags.help).toBe(true);
  });
  test("signature", () => {
    expect(signature(cmd)).toBe("demo run <name> [rest...] [flags]");
  });
});

describe("builder and registry", () => {
  test("ids and versions are checked", () => {
    expect(() => new CommandBuilder("Bad Id", "1.0.0")).toThrow();
    expect(() => new CommandBuilder("ok", "1.0")).toThrow();
    expect(() => command("ok", "1.0.0").handle(async () => undefined) && command("x", "1.0.0").arg("a", "", { variadic: true }).arg("b", "")).toThrow();
  });
  test("a command is registered once", () => {
    const r = new Registry().add(cmd);
    expect(() => r.add(cmd)).toThrow();
  });
  test("the longest path wins", () => {
    const reg = registry();
    expect(reg.find(["keys", "list"])?.cmd.id).toBe("keys.list");
    expect(reg.find(["account", "passkeys", "remove", "pk_1"])?.cmd.id).toBe("account.passkeys.remove");
    expect(reg.find(["usage"])?.cmd.id).toBe("usage");
    expect(reg.find(["nope"])).toBeNull();
  });
  test("every real command has a summary, a valid version, and approval flags where needed", () => {
    for (const c of registry().commands) {
      expect(c.summary.length).toBeGreaterThan(5);
      expect(c.version).toMatch(/^\d+\.\d+\.\d+$/);
      if (c.sensitivity === "approval") expect(c.flags.map((f) => f.name)).toEqual(expect.arrayContaining(["approval", "no-wait"]));
    }
  });
});
