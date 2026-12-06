// Release @snapfzz/cli (ADR-037). Run on main, clean, after the release gate passed:
//   bun scripts/release.ts             plan: print the next version and the changelog entry
//   bun scripts/release.ts --apply     write version, lock and CHANGELOG, commit and tag cli-v<version>
//   bun scripts/release.ts --publish   build, test and npm publish the tagged version (needs NPMJS_API_KEY)
// The version comes from the conventional commits scoped `cli` since the last cli-v tag, raised to what
// the command surface needs (commands.lock.json): breaking ("!" or BREAKING CHANGE) major, feat minor,
// fix and perf patch, one step lower while the version is 0.x. Publishing is a separate, explicit step.
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type Level, forZero, higher, next, packageNeed } from "../src/lock";
import { current, released, write } from "./lock";

const root = join(import.meta.dir, "..");
const pkgFile = join(root, "package.json");
const git = (...args: string[]) => {
  const r = spawnSync("git", args, { cwd: root, encoding: "utf8" });
  if (r.status !== 0) throw new Error(`git ${args.join(" ")}: ${r.stderr.trim()}`);
  return r.stdout.trim();
};
const sh = (cmd: string, args: string[], env: NodeJS.ProcessEnv = process.env) => {
  const r = spawnSync(cmd, args, { cwd: root, stdio: "inherit", env });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(" ")} failed.`);
};

export type Commit = { hash: string; type: string; breaking: boolean; subject: string };

/** Conventional commits scoped `cli`, from `git log` with a record separator. */
export function parseLog(log: string): Commit[] {
  return log
    .split("\x1e")
    .map((r) => r.trim())
    .filter(Boolean)
    .flatMap((r) => {
      const [hash = "", header = "", ...body] = r.split("\n");
      const m = /^(\w+)\(cli\)(!)?: (.+)$/.exec(header);
      if (!m) return [];
      return [{ hash: hash.slice(0, 7), type: m[1]!, breaking: Boolean(m[2]) || /^BREAKING[ -]CHANGE:/m.test(body.join("\n")), subject: m[3]! }];
    });
}

export function levelOf(commits: Commit[]): Level {
  let l: Level = "none";
  for (const c of commits) l = higher(l, c.breaking ? "major" : c.type === "feat" ? "minor" : c.type === "fix" || c.type === "perf" ? "patch" : "none");
  return l;
}

export function entry(version: string, date: string, commits: Commit[], surface: string[]): string {
  const group = (title: string, pick: (c: Commit) => boolean) => {
    const list = commits.filter(pick);
    return list.length ? [`### ${title}`, "", ...list.map((c) => `- ${c.subject} (${c.hash})`), ""] : [];
  };
  return [
    `## ${version} (${date})`,
    "",
    ...group("Breaking changes", (c) => c.breaking),
    ...group("Features", (c) => !c.breaking && c.type === "feat"),
    ...group("Fixes", (c) => !c.breaking && (c.type === "fix" || c.type === "perf")),
    ...(surface.length ? ["### Command changes", "", ...surface.map((s) => `- ${s}`), ""] : []),
  ].join("\n");
}

function plan() {
  const pkg = JSON.parse(readFileSync(pkgFile, "utf8")) as { version: string };
  const old = released();
  if (!old) throw new Error("commands.lock.json is missing.");
  const tags = git("tag", "--list", "cli-v*", "--sort=-v:refname").split("\n").filter(Boolean);
  const since = tags[0];
  const log = git("log", "--format=%H%n%s%n%b%x1e", ...(since ? [`${since}..HEAD`] : []), "--", ".");
  const commits = parseLog(log);
  const surface = packageNeed(old, current());
  const first = !since;
  const level = first ? "none" : higher(forZero(pkg.version, levelOf(commits)), surface.level);
  return { pkg, commits, surface, version: first ? pkg.version : next(pkg.version, level), level, since };
}

if (import.meta.main) {
  const mode = process.argv[2];
  const p = plan();
  const date = new Date().toISOString().slice(0, 10);
  const text = entry(p.version, date, p.commits, p.surface.why);
  if (!mode) {
    console.log(p.since ? `Next: ${p.version} (${p.level} since ${p.since}).` : `First release: ${p.version}.`);
    console.log(`\n${text}`);
    process.exit(0);
  }
  const branch = git("rev-parse", "--abbrev-ref", "HEAD");
  if (branch !== "main") throw new Error(`Release from main, not ${branch}.`);
  if (git("status", "--porcelain")) throw new Error("The working tree is not clean.");
  if (mode === "--apply") {
    if (p.since && p.level === "none") throw new Error("Nothing to release: no feat, fix, perf or breaking commits scoped cli.");
    const pkg = JSON.parse(readFileSync(pkgFile, "utf8")) as Record<string, unknown>;
    pkg.version = p.version;
    writeFileSync(pkgFile, `${JSON.stringify(pkg, null, 2)}\n`);
    writeFileSync(join(root, "src/version.ts"), `// Kept in step with package.json by scripts/release.ts.\nexport const VERSION = "${p.version}";\n`);
    write({ ...current(), package: p.version });
    const log = join(root, "CHANGELOG.md");
    const old = readFileSync(log, "utf8");
    const [head, ...rest] = old.split(/\n(?=## )/);
    writeFileSync(log, [head!.trimEnd(), "", text.trimEnd(), ...rest.map((r) => `\n${r.trimEnd()}`)].join("\n") + "\n");
    sh("bun", ["scripts/docs.ts"]);
    git("add", "package.json", "src/version.ts", "commands.lock.json", "CHANGELOG.md", "docs/reference.md");
    git("commit", "-m", `chore(cli): release ${p.version}`);
    git("tag", "-a", `cli-v${p.version}`, "-m", `@snapfzz/cli ${p.version}`);
    console.log(`Tagged cli-v${p.version}. Push main and the tag, then run --publish.`);
  } else if (mode === "--publish") {
    const token = process.env.NPMJS_API_KEY;
    if (!token) throw new Error("NPMJS_API_KEY is not set.");
    if (!git("tag", "--points-at", "HEAD").split("\n").includes(`cli-v${p.pkg.version}`)) throw new Error(`HEAD is not tagged cli-v${p.pkg.version}.`);
    sh("bun", ["run", "typecheck"]);
    sh("bun", ["run", "test"]);
    sh("bun", ["scripts/build.ts"]);
    // The token goes to npm through a temporary config file, never on a command line.
    const dir = mkdtempSync(join(tmpdir(), "snapfzz-npm-"));
    const npmrc = join(dir, ".npmrc");
    writeFileSync(npmrc, "//registry.npmjs.org/:_authToken=${NPMJS_API_KEY}\n", { mode: 0o600 });
    try {
      sh("npm", ["publish", "--access", "public", "--provenance=false"], { ...process.env, NPM_CONFIG_USERCONFIG: npmrc });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
    console.log(`Published @snapfzz/cli ${p.pkg.version}.`);
  } else {
    throw new Error("Use no flag (plan), --apply or --publish.");
  }
}
