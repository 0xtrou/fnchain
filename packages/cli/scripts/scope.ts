// Conventional guard for the CLI (ADR-037, ADR-039): a commit that changes packages/cli/ must be scoped
// `cli` (feat(cli): …) and touch nothing outside the package, so each changelog line names the CLI. The
// app release commit (chore(release): x.y.z) writes the one version everywhere and is the only exception.
// Run by the release gate over the merged commits.
//   bun scripts/scope.ts <from> <to>
import { spawnSync } from "node:child_process";

const git = (...args: string[]) => spawnSync("git", args, { encoding: "utf8" }).stdout.trim();

export function check(commits: { hash: string; header: string; files: string[] }[]): string[] {
  const out: string[] = [];
  for (const c of commits) {
    const cli = c.files.filter((f) => f.startsWith("packages/cli/"));
    if (!cli.length || c.header.startsWith("Merge ") || /^chore\(release\): /.test(c.header)) continue;
    if (!/^\w+\(cli\)!?: /.test(c.header)) out.push(`${c.hash} changes packages/cli but is not scoped cli: "${c.header}"`);
    const outside = c.files.filter((f) => !f.startsWith("packages/cli/") && f !== "bun.lock");
    if (outside.length) out.push(`${c.hash} mixes packages/cli with other files (${outside.slice(0, 3).join(", ")}${outside.length > 3 ? ", …" : ""}); split it.`);
  }
  return out;
}

if (import.meta.main) {
  const [from = "origin/main", to = "HEAD"] = process.argv.slice(2);
  const hashes = git("rev-list", "--no-merges", `${from}..${to}`).split("\n").filter(Boolean);
  const commits = hashes.map((hash) => ({ hash: hash.slice(0, 7), header: git("log", "-1", "--format=%s", hash), files: git("diff-tree", "--no-commit-id", "--name-only", "-r", hash).split("\n").filter(Boolean) }));
  const errs = check(commits);
  if (errs.length) {
    console.error(`cli commits: ${errs.length} problem(s)\n${errs.map((e) => `  - ${e}`).join("\n")}`);
    process.exit(1);
  }
  console.log(`cli commits ok (${commits.length} checked).`);
}
