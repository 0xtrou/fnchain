// Release gate: everything that must hold before code reaches main (DEC-022).
// It runs locally from the pre-merge-commit hook when merging into main, and
// does not depend on CI. Run it by hand with `bun run gate`.
import { spawnSync } from 'node:child_process';
import { existsSync } from 'node:fs';

type Step = { name: string; cmd: string[]; when?: () => boolean };

const hasRust = (): boolean => existsSync('Cargo.toml');
const hasWeb = (): boolean => existsSync('packages/web/package.json');
const hasCli = (): boolean => existsSync('packages/cli/package.json');
// The commits being merged: from main to the incoming head (MERGE_HEAD), or to HEAD.
const range = (): string[] => {
  const head = spawnSync('git', ['rev-parse', '-q', '--verify', 'MERGE_HEAD'], { encoding: 'utf8' }).stdout.trim();
  return ['--from', 'HEAD', '--to', head || 'HEAD'];
};

const steps: Step[] = [
  { name: 'file length (< 1,000 lines)', cmd: ['bun', 'scripts/check-lines.ts'] },
  { name: 'no unfinished-code markers', cmd: ['bun', 'scripts/check-comments.ts'] },
  { name: 'commit messages', cmd: ['bunx', 'commitlint', ...range()] },
  { name: 'script tests (deploy guard)', cmd: ['bun', 'test', 'scripts'] },
  { name: 'one version across the app', cmd: ['bun', 'scripts/version.ts', '--check'] },
  { name: 'catalog README matches apis.json', cmd: ['bun', 'run', 'catalog:check'] },
  { name: 'pricing config is valid', cmd: ['bun', 'run', 'config:check'] },
  { name: 'contracts index matches the package', cmd: ['bun', 'run', 'contracts:check'] },
  { name: 'SQL statements use indexes', cmd: ['bun', 'scripts/check-sql-plans.ts'] },
  { name: 'SQL check tests', cmd: ['bun', 'test', 'scripts/check-sql-plans.test.ts'] },
  { name: 'rustfmt', cmd: ['cargo', 'fmt', '--all', '--check'], when: hasRust },
  { name: 'clippy', cmd: ['cargo', 'clippy', '--workspace', '--all-targets', '--', '-D', 'warnings'], when: hasRust },
  { name: 'cargo test', cmd: ['cargo', 'test', '--workspace', '-q'], when: hasRust },
  { name: 'generated docs match the code', cmd: ['bun', 'run', 'docs:check'], when: hasRust },
  { name: 'web typecheck', cmd: ['bun', 'run', '--filter', '@snapfzz-api/web', 'typecheck'], when: hasWeb },
  { name: 'web tests', cmd: ['bun', 'run', '--filter', '@snapfzz-api/web', 'test'], when: hasWeb },
  { name: 'cli typecheck', cmd: ['bun', 'run', '--filter', '@snapfzz/cli', 'typecheck'], when: hasCli },
  { name: 'cli tests', cmd: ['bun', 'run', '--filter', '@snapfzz/cli', 'test'], when: hasCli },
  { name: 'cli commands versioned (commands.lock.json)', cmd: ['bun', 'packages/cli/scripts/lock.ts', '--check'], when: hasCli },
  { name: 'cli commits scoped cli', cmd: ['bun', 'packages/cli/scripts/scope.ts', 'HEAD', range()[3]!], when: hasCli },
];

let failed = 0;
for (const s of steps) {
  if (s.when && !s.when()) continue;
  const started = Date.now();
  const r = spawnSync(s.cmd[0]!, s.cmd.slice(1), { stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8' });
  const secs = ((Date.now() - started) / 1000).toFixed(1);
  if (r.status === 0) {
    console.log(`  ok    ${s.name} (${secs}s)`);
  } else {
    failed++;
    console.log(`  FAIL  ${s.name} (${secs}s)`);
    console.log((r.stdout + r.stderr).trim().split('\n').slice(-30).map((l) => `        ${l}`).join('\n'));
  }
}
if (failed > 0) {
  console.error(`release gate: ${failed} step(s) failed. Fix them before merging into main.`);
  process.exit(1);
}
console.log('release gate: passed');
