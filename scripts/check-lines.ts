// Blocks text files of 1,000 lines or more (founder rule, DEC-022).
// Usage:
//   bun scripts/check-lines.ts           every tracked file (release gate)
//   bun scripts/check-lines.ts --staged  files staged for commit (pre-commit hook)
import { spawnSync } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';

export const MAX_LINES = 999;

// Files that may be longer, each with a reason. Keep this list short.
const EXEMPT: { pattern: RegExp; reason: string }[] = [
  { pattern: /(^|\/)(Cargo\.lock|bun\.lock)$/, reason: 'lockfile, written by the package manager' },
  { pattern: /^packages\/docs\/generated\//, reason: 'generated from code by snapfzz-docs, never edited' },
  { pattern: /(^|\/)[^/]+\.lock\.json$/, reason: 'lock file written by a tool (versions.lock.json, commands.lock.json); grows with every API or command (founder, 2026-12-06)' },
  { pattern: /^packages\/catalog\/apis\.json$/, reason: 'catalog data, one entry per API (ADR-010)' },
  { pattern: /^packages\/contracts\/[a-z]+\/[^/]+\/(abi|idl)\.json$/, reason: 'official ABI or IDL copied from its published source, never hand-written (ADR-051)' },
];

const git = (args: string[]): string => {
  const r = spawnSync('git', args, { encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')} failed: ${r.stderr}`);
  return r.stdout;
};

const staged = process.argv.includes('--staged');
const files = (staged
  ? git(['diff', '--cached', '--name-only', '--diff-filter=ACMR'])
  : git(['ls-files'])
).split('\n').filter(Boolean);

const tooLong: string[] = [];
for (const file of files) {
  if (EXEMPT.some((e) => e.pattern.test(file))) continue;
  // Staged mode checks the staged content, not the working copy.
  let text: string;
  if (staged) {
    const r = spawnSync('git', ['show', `:${file}`], { encoding: 'buffer', maxBuffer: 64 * 1024 * 1024 });
    if (r.status !== 0) continue;
    if (r.stdout.includes(0)) continue; // binary
    text = r.stdout.toString('utf8');
  } else {
    if (!existsSync(file)) continue;
    const buf = readFileSync(file);
    if (buf.includes(0)) continue; // binary
    text = buf.toString('utf8');
  }
  const lines = text.length === 0 ? 0 : text.split('\n').length - (text.endsWith('\n') ? 1 : 0);
  if (lines > MAX_LINES) tooLong.push(`${file}: ${lines} lines`);
}

if (tooLong.length > 0) {
  console.error(`Files must stay under 1,000 lines. Split these into smaller modules:`);
  for (const f of tooLong) console.error(`  ${f}`);
  process.exit(1);
}
console.log(`lines ok: ${files.length} files under 1,000 lines`);
