// Command factory builder (ADR-036, mirrors ADR-027): every command is built with
// `command(id, "MAJOR.MINOR.PATCH")` and registered once. Help, completion, the generated reference
// and commands.lock.json all come from the registry, so a command cannot exist without them.
import { CliError, usage } from "./errors";

export type FlagType = "boolean" | "string" | "number";
export type FlagSpec = { name: string; type: FlagType; describe: string; short?: string; values?: readonly string[]; required?: boolean; default?: string | number | boolean };
export type ArgSpec = { name: string; describe: string; required: boolean; variadic?: boolean };
export type Values = Record<string, string | number | boolean | undefined>;
export type Parsed = { args: Record<string, string | string[] | undefined>; flags: Values };

/** What a command needs from its runtime. Given by the CLI, faked in tests. */
export interface Context {
  readonly json: boolean;
  readonly quiet: boolean;
  out(text: string): void;
  err(text: string): void;
}

export type Handler<C extends Context = Context> = (p: Parsed, ctx: C) => Promise<unknown>;

export type Sensitivity = "read" | "write" | "approval";

export type Command<C extends Context = Context> = {
  id: string;
  version: string;
  path: string[];
  summary: string;
  args: ArgSpec[];
  flags: FlagSpec[];
  examples: string[];
  sensitivity: Sensitivity;
  run: Handler<C>;
};

const SEMVER = /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$/;
const ID = /^[a-z][a-z0-9-]*(\.[a-z][a-z0-9-]*)*$/;
const FLAG = /^[a-z][a-z0-9-]*$/;

export class CommandBuilder<C extends Context = Context> {
  private c: Omit<Command<C>, "run"> & { run?: Handler<C> };

  constructor(id: string, version: string) {
    if (!ID.test(id)) throw new Error(`Command id "${id}" must be dot-separated lowercase words.`);
    if (!SEMVER.test(version)) throw new Error(`Command ${id}: version "${version}" is not MAJOR.MINOR.PATCH.`);
    this.c = { id, version, path: id.split("."), summary: "", args: [], flags: [], examples: [], sensitivity: "read" };
  }
  summary(text: string): this {
    this.c.summary = text;
    return this;
  }
  arg(name: string, describe: string, o: { required?: boolean; variadic?: boolean } = {}): this {
    const last = this.c.args.at(-1);
    if (last?.variadic) throw new Error(`Command ${this.c.id}: no argument after variadic "${last.name}".`);
    if (o.required !== false && last && !last.required) throw new Error(`Command ${this.c.id}: required "${name}" after an optional argument.`);
    this.c.args.push({ name, describe, required: o.required !== false, variadic: o.variadic });
    return this;
  }
  flag(name: string, type: FlagType, describe: string, o: Omit<FlagSpec, "name" | "type" | "describe"> = {}): this {
    if (!FLAG.test(name)) throw new Error(`Command ${this.c.id}: flag "${name}" must be lowercase words with dashes.`);
    if (this.c.flags.some((f) => f.name === name) || GLOBAL_FLAGS.some((f) => f.name === name)) throw new Error(`Command ${this.c.id}: flag "${name}" is defined twice.`);
    this.c.flags.push({ name, type, describe, ...o });
    return this;
  }
  example(line: string): this {
    this.c.examples.push(line);
    return this;
  }
  /** A change that needs an approval on the website when it comes from the CLI. */
  needsApproval(): this {
    this.c.sensitivity = "approval";
    this.flag("no-wait", "boolean", "Print the approval link and exit instead of waiting for it.");
    this.flag("approval", "string", "Use an approval you already have (from --no-wait).");
    return this;
  }
  writes(): this {
    this.c.sensitivity = "write";
    return this;
  }
  handle(run: Handler<C>): Command<C> {
    if (!this.c.summary) throw new Error(`Command ${this.c.id} has no summary.`);
    return { ...this.c, run };
  }
}

export const command = <C extends Context = Context>(id: string, version: string) => new CommandBuilder<C>(id, version);

/** Flags every command takes. */
export const GLOBAL_FLAGS: FlagSpec[] = [
  { name: "json", type: "boolean", describe: "Print JSON instead of text." },
  { name: "no-color", type: "boolean", describe: "Print without colour." },
  { name: "quiet", type: "boolean", short: "q", describe: "Print only what a script needs." },
  { name: "help", type: "boolean", short: "h", describe: "Show help for the command." },
];

export class Registry<C extends Context = Context> {
  readonly commands: Command<C>[] = [];

  add(...cmds: Command<C>[]): this {
    for (const c of cmds) {
      if (this.commands.some((x) => x.id === c.id)) throw new Error(`Command ${c.id} is registered twice.`);
      const clash = this.commands.find((x) => c.id.startsWith(`${x.id}.`) || x.id.startsWith(`${c.id}.`));
      if (clash && clash.args.length > 0 && c.args.length > 0) throw new Error(`Commands ${clash.id} and ${c.id} both take arguments.`);
      this.commands.push(c);
    }
    return this;
  }

  /** The longest command path that matches the words. */
  find(words: string[]): { cmd: Command<C>; rest: string[] } | null {
    let best: Command<C> | null = null;
    for (const c of this.commands) {
      if (c.path.length <= words.length && c.path.every((p, i) => p === words[i]) && (!best || c.path.length > best.path.length)) best = c;
    }
    return best ? { cmd: best, rest: words.slice(best.path.length) } : null;
  }

  /** Subcommands under a group word, for help and typo hints. */
  children(prefix: string[]): Command<C>[] {
    return this.commands.filter((c) => c.path.length > prefix.length && prefix.every((p, i) => c.path[i] === p));
  }
}

function coerce(f: FlagSpec, raw: string): string | number {
  if (f.values && !f.values.includes(raw)) throw usage(`--${f.name} must be one of: ${f.values.join(", ")}.`);
  if (f.type !== "number") return raw;
  const n = Number(raw);
  if (raw.trim() === "" || !Number.isFinite(n)) throw usage(`--${f.name} must be a number.`);
  return n;
}

/** Parse the words after the command path. `--` ends flags. */
export function parse(cmd: Command<never> | Command, words: string[]): Parsed {
  const specs = [...cmd.flags, ...GLOBAL_FLAGS];
  const flags: Values = {};
  const positional: string[] = [];
  for (let i = 0; i < words.length; i++) {
    const w = words[i]!;
    if (w === "--") {
      positional.push(...words.slice(i + 1));
      break;
    }
    if (w.startsWith("--") || (w.startsWith("-") && w.length === 2 && !/\d/.test(w[1]!))) {
      const [rawName, inline] = w.startsWith("--") ? (w.slice(2).split(/=(.*)/s) as [string, string?]) : [w.slice(1)];
      const negated = rawName.startsWith("no-") && !specs.some((f) => f.name === rawName);
      const name = negated ? rawName.slice(3) : rawName;
      const f = specs.find((s) => s.name === name || (w.length === 2 && s.short === name));
      if (!f) throw usage(`Unknown flag ${w}.`, `Run fnchain ${cmd.path.join(" ")} --help.`);
      if (f.type === "boolean") {
        if (inline !== undefined) throw usage(`--${f.name} takes no value.`);
        flags[f.name] = !negated;
        continue;
      }
      const value = inline ?? words[++i];
      if (value === undefined) throw usage(`--${f.name} needs a value.`);
      flags[f.name] = coerce(f, value);
      continue;
    }
    positional.push(w);
  }
  for (const f of specs) {
    if (flags[f.name] === undefined && f.default !== undefined) flags[f.name] = f.default;
    if (f.required && flags[f.name] === undefined && !flags.help) throw usage(`--${f.name} is required.`);
  }
  const args: Parsed["args"] = {};
  cmd.args.forEach((a, i) => {
    if (a.variadic) args[a.name] = positional.slice(i);
    else args[a.name] = positional[i];
    if (a.required && !flags.help && (args[a.name] === undefined || (Array.isArray(args[a.name]) && (args[a.name] as string[]).length === 0))) {
      throw usage(`Missing <${a.name}>.`, `Usage: fnchain ${signature(cmd)}`);
    }
  });
  const extra = cmd.args.some((a) => a.variadic) ? 0 : positional.length - cmd.args.length;
  if (extra > 0 && !flags.help) throw usage(`Unexpected argument "${positional[cmd.args.length]}".`, `Usage: fnchain ${signature(cmd)}`);
  return { args, flags };
}

export function signature(cmd: Pick<Command, "path" | "args" | "flags">): string {
  const a = cmd.args.map((x) => (x.required ? `<${x.name}${x.variadic ? "..." : ""}>` : `[${x.name}${x.variadic ? "..." : ""}]`));
  const req = cmd.flags.filter((f) => f.required).map((f) => `--${f.name} <${f.type === "number" ? "n" : "value"}>`);
  return [...cmd.path, ...a, ...req, ...(cmd.flags.some((f) => !f.required) ? ["[flags]"] : [])].join(" ");
}

export function failIfMissing<T>(v: T | undefined | null, what: string): T {
  if (v === undefined || v === null || v === "") throw new CliError(`${what} is missing.`);
  return v;
}
