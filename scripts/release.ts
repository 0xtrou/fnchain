// Release the whole app under one version (DEC-057, ADR-039). Run on main, clean, after the release gate:
//   bun scripts/release.ts             plan: print the next version and the changelog entry
//   bun scripts/release.ts --apply     write the version everywhere, the CLI lock and CHANGELOG.md, commit and tag v<version>
//   bun scripts/release.ts --apply --patch   the same, at least a patch: for a published change that landed as refactor or chore
//   bun scripts/release.ts --publish   build, test and npm publish @snapfzz/cli at the tagged version (needs NPMJS_API_KEY)
// The version comes from every conventional commit since the last v* tag: breaking ("!" or BREAKING CHANGE)
// major, feat minor, fix and perf patch, one step lower while the version is 0.x, raised to what the CLI
// command surface needs (packages/cli/commands.lock.json). Deploying stays `bun scripts/deploy.ts`.
import { spawnSync } from 'node:child_process';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { type Level, forZero, higher, next, packageNeed } from '../packages/cli/src/lock';
import { current, released, write } from '../packages/cli/scripts/lock';
import { appVersion, mismatches, writeVersion } from './version';

const ROOT = join(import.meta.dir, '..');
const CLI = join(ROOT, 'packages/cli');
const git = (...args: string[]) => {
  const r = spawnSync('git', args, { cwd: ROOT, encoding: 'utf8' });
  if (r.status !== 0) throw new Error(`git ${args.join(' ')}: ${r.stderr.trim()}`);
  return r.stdout.trim();
};
const sh = (cmd: string, args: string[], cwd: string, env: NodeJS.ProcessEnv = process.env) => {
  const r = spawnSync(cmd, args, { cwd, stdio: 'inherit', env });
  if (r.status !== 0) throw new Error(`${cmd} ${args.join(' ')} failed.`);
};

export type Commit = { hash: string; type: string; scope: string | null; breaking: boolean; subject: string };

/** Conventional commits from `git log --format=%H%n%s%n%b%x1e`. Merge and release commits are skipped. */
export function parseLog(log: string): Commit[] {
  return log
    .split('\x1e')
    .map((r) => r.trim())
    .filter(Boolean)
    .flatMap((r) => {
      const [hash = '', header = '', ...body] = r.split('\n');
      const m = /^(\w+)(?:\(([\w-]+)\))?(!)?: (.+)$/.exec(header);
      if (!m || (m[1] === 'chore' && m[2] === 'release')) return [];
      return [{ hash: hash.slice(0, 7), type: m[1]!, scope: m[2] ?? null, breaking: Boolean(m[3]) || /^BREAKING[ -]CHANGE:/m.test(body.join('\n')), subject: m[4]! }];
    });
}

export function levelOf(commits: Commit[]): Level {
  let l: Level = 'none';
  for (const c of commits) l = higher(l, c.breaking ? 'major' : c.type === 'feat' ? 'minor' : c.type === 'fix' || c.type === 'perf' ? 'patch' : 'none');
  return l;
}

export function entry(version: string, date: string, commits: Commit[], surface: string[]): string {
  const line = (c: Commit) => `- ${c.scope ? `**${c.scope}**: ` : ''}${c.subject} (${c.hash})`;
  const group = (title: string, pick: (c: Commit) => boolean) => {
    const list = commits.filter(pick);
    return list.length ? [`### ${title}`, '', ...list.map(line), ''] : [];
  };
  return [
    `## ${version} (${date})`,
    '',
    ...group('Breaking changes', (c) => c.breaking),
    ...group('Features', (c) => !c.breaking && c.type === 'feat'),
    ...group('Fixes', (c) => !c.breaking && (c.type === 'fix' || c.type === 'perf')),
    ...group('Other changes', (c) => !c.breaking && c.type === 'refactor'),
    ...(surface.length ? ['### CLI command changes', '', ...surface.map((s) => `- ${s}`), ''] : []),
  ].join('\n');
}

function plan(atLeastPatch = false) {
  const version = appVersion();
  const old = released();
  if (!old) throw new Error('packages/cli/commands.lock.json is missing.');
  const tags = git('tag', '--list', 'v*', '--sort=-v:refname').split('\n').filter(Boolean);
  const since = tags[0];
  const commits = parseLog(git('log', '--no-merges', '--format=%H%n%s%n%b%x1e', ...(since ? [`${since}..HEAD`] : [])));
  const surface = packageNeed(old, current());
  const first = !since;
  const found = higher(forZero(version, levelOf(commits)), surface.level);
  const level = first ? 'none' : atLeastPatch ? higher(found, 'patch') : found;
  return { version, commits, surface, next: first ? version : next(version, level), level, since };
}

function publish(version: string) {
  const token = process.env.NPMJS_API_KEY;
  if (!token) throw new Error('NPMJS_API_KEY is not set.');
  if (!git('tag', '--points-at', 'HEAD').split('\n').includes(`v${version}`)) throw new Error(`HEAD is not tagged v${version}.`);
  sh('bun', ['run', 'typecheck'], CLI);
  sh('bun', ['run', 'test'], CLI);
  sh('bun', ['scripts/build.ts'], CLI);
  // The token goes to npm through a temporary config file, never on a command line.
  const dir = mkdtempSync(join(tmpdir(), 'snapfzz-npm-'));
  const npmrc = join(dir, '.npmrc');
  writeFileSync(npmrc, '//registry.npmjs.org/:_authToken=${NPMJS_API_KEY}\n', { mode: 0o600 });
  try {
    sh('npm', ['publish', '--access', 'public', '--provenance=false'], CLI, { ...process.env, NPM_CONFIG_USERCONFIG: npmrc });
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  console.log(`Published @snapfzz/cli ${version}.`);
}

if (import.meta.main) {
  const mode = process.argv[2];
  const p = plan(process.argv.includes('--patch'));
  const date = new Date().toISOString().slice(0, 10);
  const text = entry(p.next, date, p.commits, p.surface.why);
  if (!mode) {
    console.log(p.since ? `Next: ${p.next} (${p.level} since ${p.since}).` : `First release: ${p.next}.`);
    console.log(`\n${text}`);
    process.exit(0);
  }
  const branch = git('rev-parse', '--abbrev-ref', 'HEAD');
  if (branch !== 'main') throw new Error(`Release from main, not ${branch}.`);
  if (git('status', '--porcelain')) throw new Error('The working tree is not clean.');
  if (mode === '--apply') {
    if (p.since && p.level === 'none') throw new Error('Nothing to release: no feat, fix, perf or breaking commits since the last tag.');
    const files = writeVersion(p.next);
    write({ ...current(), package: p.next });
    const log = join(ROOT, 'CHANGELOG.md');
    const old = readFileSync(log, 'utf8');
    const [head, ...rest] = old.split(/\n(?=## )/);
    writeFileSync(log, [head!.trimEnd(), '', text.trimEnd(), ...rest.map((r) => `\n${r.trimEnd()}`)].join('\n') + '\n');
    sh('bun', ['scripts/docs.ts'], CLI);
    sh('cargo', ['update', '--workspace', '--offline'], ROOT);
    // bun.lock carries each workspace version too.
    sh('bun', ['install', '--lockfile-only'], ROOT);
    // The generated reference carries the app version, so it is written again at the new one.
    sh('bun', ['run', 'docs:build'], ROOT);
    const bad = mismatches();
    if (bad.length) throw new Error(`Versions disagree after writing:\n${bad.join('\n')}`);
    git('add', ...files, 'Cargo.lock', 'bun.lock', 'packages/cli/commands.lock.json', 'packages/cli/docs/reference.md', 'packages/docs', 'CHANGELOG.md');
    git('commit', '-m', `chore(release): ${p.next}`);
    git('tag', '-a', `v${p.next}`, '-m', `Snapfzz ${p.next}`);
    console.log(`Tagged v${p.next}. Push main and the tag, then run --publish for the CLI and scripts/deploy.ts for the platform.`);
  } else if (mode === '--publish') {
    publish(p.version);
  } else {
    throw new Error('Use no flag (plan), --apply or --publish.');
  }
}
