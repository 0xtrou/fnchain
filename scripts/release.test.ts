import { describe, expect, test } from 'bun:test';
import { entry, levelOf, parseLog } from './release';
import { appVersion, mismatches } from './version';

describe('app release notes from conventional commits', () => {
  const log = [
    'aaaaaaa1\nfeat(cli): logs tail\n\n\x1e',
    'bbbbbbb2\nfix(web): quote names\n\n\x1e',
    'ccccccc3\nchore(release): 0.1.0\n\n\x1e',
    'ddddddd4\nrefactor(gateway)!: drop v0 routes\n\n\x1e',
    'eeeeeee5\nfeat: no scope\n\nBREAKING CHANGE: y\x1e',
  ].join('');
  test('every scope counts, release commits are skipped, breaking marks are read', () => {
    const c = parseLog(log);
    expect(c.map((x) => [x.type, x.scope, x.breaking])).toEqual([
      ['feat', 'cli', false],
      ['fix', 'web', false],
      ['refactor', 'gateway', true],
      ['feat', null, true],
    ]);
    expect(levelOf(c)).toBe('major');
    expect(levelOf(c.slice(0, 2))).toBe('minor');
    expect(levelOf(c.slice(1, 2))).toBe('patch');
  });
  test('the changelog entry names the scope of each line', () => {
    const text = entry('0.2.0', '2026-12-06', parseLog(log), ['logs.tail added']);
    expect(text).toContain('## 0.2.0 (2026-12-06)');
    expect(text).toContain('- **cli**: logs tail (aaaaaaa)');
    expect(text).toContain('### CLI command changes');
  });
});

describe('one version across the app', () => {
  test('every package, the CLI and its lock carry the Cargo.toml version', () => {
    expect(appVersion()).toMatch(/^\d+\.\d+\.\d+$/);
    expect(mismatches()).toEqual([]);
  });
  test('refactor commits are listed under other changes', () => {
    const log = 'abc1234\nrefactor(cli): status prints the status page link\n\x1e';
    const text = entry('0.1.6', '2026-12-07', parseLog(log), []);
    expect(text).toContain('### Other changes');
    expect(text).toContain('**cli**: status prints the status page link');
  });
});
