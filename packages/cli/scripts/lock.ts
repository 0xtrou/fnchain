// commands.lock.json: the command surface as last released (ADR-037).
//   bun scripts/lock.ts --check   fail when a changed command keeps its version, or versions disagree
//   bun scripts/lock.ts --init    write the lock from the code (first release only)
// The app release script (scripts/release.ts, ADR-039) rewrites the lock; nothing else does.
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type Lock, lockOf, problems } from "../src/lock";
import { registry } from "../src/registry";
import { VERSION } from "../src/version";

const root = join(import.meta.dir, "..");
const file = join(root, "commands.lock.json");
const pkg = JSON.parse(readFileSync(join(root, "package.json"), "utf8")) as { version: string };

export const current = (): Lock => lockOf(registry().commands, pkg.version);
export const released = (): Lock | null => (existsSync(file) ? (JSON.parse(readFileSync(file, "utf8")) as Lock) : null);
export const write = (l: Lock) => writeFileSync(file, `${JSON.stringify(l, null, 2)}\n`);

if (import.meta.main) {
  const mode = process.argv[2];
  if (mode === "--init") {
    if (released()) throw new Error("commands.lock.json exists; releases update it.");
    write(current());
    console.log(`commands.lock.json written for ${pkg.version}.`);
  } else if (mode === "--check") {
    const errs: string[] = [];
    if (VERSION !== pkg.version) errs.push(`src/version.ts says ${VERSION}, package.json says ${pkg.version}.`);
    const old = released();
    if (!old) errs.push("commands.lock.json is missing: run bun scripts/lock.ts --init.");
    else {
      if (old.package !== pkg.version) errs.push(`package.json is ${pkg.version} but the lock was released as ${old.package}; only the release script changes the version.`);
      errs.push(...problems(old, current()));
    }
    if (errs.length) {
      console.error(`cli lock: ${errs.length} problem(s)\n${errs.map((e) => `  - ${e}`).join("\n")}`);
      process.exit(1);
    }
    console.log(`cli lock ok: ${Object.keys(current().commands).length} commands, package ${pkg.version}.`);
  } else {
    console.error("Use --check or --init.");
    process.exit(2);
  }
}
