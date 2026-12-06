// The command surface as data, and the rules for changing it (ADR-037). commands.lock.json records
// every command's arguments, flags and version as released. A change that can break a script (a
// command, argument or flag removed, a flag's type or allowed values narrowed, something optional
// made required, a different approval rule) needs a major bump of that command; an addition needs a
// minor bump. The package version moves at least as far as its largest command bump, one step lower
// while the package is 0.x (breaking → minor, feature → patch).
import type { Command } from "./builder";

export type Surface = {
  version: string;
  sensitivity: string;
  args: { name: string; required: boolean; variadic: boolean }[];
  flags: { name: string; type: string; required: boolean; short: string | null; values: string[] | null }[];
};
export type Lock = { package: string; commands: Record<string, Surface> };
export type Level = "none" | "patch" | "minor" | "major";

const RANK: Record<Level, number> = { none: 0, patch: 1, minor: 2, major: 3 };
const max = (a: Level, b: Level): Level => (RANK[a] >= RANK[b] ? a : b);

type AnyCommand = Pick<Command, "id" | "version" | "sensitivity" | "args" | "flags">;

export function surface(c: AnyCommand): Surface {
  return {
    version: c.version,
    sensitivity: c.sensitivity,
    args: c.args.map((a) => ({ name: a.name, required: a.required, variadic: Boolean(a.variadic) })),
    flags: [...c.flags]
      .sort((a, b) => a.name.localeCompare(b.name))
      .map((f) => ({ name: f.name, type: f.type, required: Boolean(f.required), short: f.short ?? null, values: f.values ? [...f.values] : null })),
  };
}

export function lockOf(list: readonly AnyCommand[], pkg: string): Lock {
  const commands: Record<string, Surface> = {};
  for (const c of [...list].sort((a, b) => a.id.localeCompare(b.id))) commands[c.id] = surface(c);
  return { package: pkg, commands };
}

/** What a change to one command needs, with the reasons. */
export function needed(old: Surface, now: Surface): { level: Level; why: string[] } {
  const why: string[] = [];
  let level: Level = "none";
  const brk = (s: string) => {
    why.push(s);
    level = "major";
  };
  const add = (s: string) => {
    why.push(s);
    level = max(level, "minor");
  };
  if (old.sensitivity !== now.sensitivity) brk(`approval rule ${old.sensitivity} → ${now.sensitivity}`);
  old.args.forEach((a, i) => {
    const b = now.args[i];
    if (!b) return brk(`argument <${a.name}> removed`);
    if (a.name !== b.name) brk(`argument ${i + 1} renamed <${a.name}> → <${b.name}>`);
    if (!a.required && b.required) brk(`argument <${b.name}> became required`);
    if (a.variadic !== b.variadic) brk(`argument <${b.name}> ${b.variadic ? "became" : "stopped being"} variadic`);
  });
  for (const b of now.args.slice(old.args.length)) (b.required ? brk : add)(`argument <${b.name}> added${b.required ? " as required" : ""}`);
  for (const f of old.flags) {
    const g = now.flags.find((x) => x.name === f.name);
    if (!g) {
      brk(`flag --${f.name} removed`);
      continue;
    }
    if (f.type !== g.type) brk(`flag --${f.name} type ${f.type} → ${g.type}`);
    if (!f.required && g.required) brk(`flag --${f.name} became required`);
    if (f.short && f.short !== g.short) brk(`flag -${f.short} removed`);
    if (g.values && (!f.values || f.values.some((v) => !g.values!.includes(v)))) brk(`flag --${f.name} allows fewer values`);
    if (f.values && (!g.values || g.values.some((v) => !f.values!.includes(v)))) add(`flag --${f.name} allows more values`);
    if (!f.short && g.short) add(`flag -${g.short} added`);
  }
  for (const g of now.flags.filter((x) => !old.flags.some((f) => f.name === x.name))) (g.required ? brk : add)(`flag --${g.name} added${g.required ? " as required" : ""}`);
  return { level, why };
}

const parts = (v: string) => v.split(".").map(Number) as [number, number, number];

/** The bump from one version to the next, or null when it goes backwards. */
export function bump(from: string, to: string): Level | null {
  const [a, b, c] = parts(from);
  const [x, y, z] = parts(to);
  if (x !== a) return x > a ? "major" : null;
  if (y !== b) return y > b ? "minor" : null;
  if (z !== c) return z > c ? "patch" : null;
  return "none";
}

/** Shift a level down one step while the version is 0.x. */
export const forZero = (version: string, l: Level): Level => (parts(version)[0] !== 0 ? l : l === "major" ? "minor" : l === "minor" ? "patch" : l);

/** Commands whose version does not cover their change since the lock. Empty means all are versioned. */
export function problems(old: Lock, now: Lock): string[] {
  const out: string[] = [];
  for (const [id, s] of Object.entries(old.commands)) {
    const n = now.commands[id];
    if (!n) continue;
    const { level, why } = needed(s, n);
    const did = bump(s.version, n.version);
    if (did === null) out.push(`${id}: version went back from ${s.version} to ${n.version}.`);
    else if (RANK[did] < RANK[level]) out.push(`${id}: needs a ${level} bump (is ${n.version}, released ${s.version}): ${why.join("; ")}.`);
  }
  return out;
}

/** The package bump the surface change needs: removed or broken commands major, additions minor. */
export function packageNeed(old: Lock, now: Lock): { level: Level; why: string[] } {
  let level: Level = "none";
  const why: string[] = [];
  for (const [id, s] of Object.entries(old.commands)) {
    const n = now.commands[id];
    if (!n) {
      level = "major";
      why.push(`${id} removed`);
      continue;
    }
    const d = needed(s, n);
    if (d.level !== "none") why.push(`${id}: ${d.why.join("; ")}`);
    level = max(level, d.level);
  }
  for (const id of Object.keys(now.commands)) {
    if (!old.commands[id]) {
      level = max(level, "minor");
      why.push(`${id} added`);
    }
  }
  return { level: forZero(old.package, level), why };
}

export const higher = max;

export function next(version: string, l: Level): string {
  const [a, b, c] = parts(version);
  if (l === "major") return `${a + 1}.0.0`;
  if (l === "minor") return `${a}.${b + 1}.0`;
  if (l === "patch") return `${a}.${b}.${c + 1}`;
  return version;
}
