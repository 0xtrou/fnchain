import { describe, expect, test } from 'bun:test';
import { spawnSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { commitRange, gitCommitRange } from './commit-range';

describe('the commits the release gate checks', () => {
  test('the hook checks the commits being merged', () => {
    expect(commitRange('merge-head', 'base')).toEqual({ from: 'HEAD', to: 'merge-head' });
  });

  test('run by hand it checks the branch, and nothing where there is no main to compare with', () => {
    expect(commitRange('', 'base')).toEqual({ from: 'base', to: 'HEAD' });
    expect(commitRange('', '')).toEqual({ from: 'HEAD', to: 'HEAD' });
  });

  test('the range comes from git: everything after the branch left main', () => {
    const dir = mkdtempSync(join(tmpdir(), 'commit-range-'));
    const git = (...args: string[]) => spawnSync('git', args, { cwd: dir, encoding: 'utf8' });
    const out = (...args: string[]) => git(...args).stdout.trim();
    const commit = (message: string) =>
      git(
        '-c',
        'user.name=t',
        '-c',
        'user.email=t@mail.localhost',
        'commit',
        '-q',
        '--allow-empty',
        '-m',
        message
      );
    try {
      git('init', '-q', '-b', 'main');
      commit('first');
      const first = out('rev-parse', 'HEAD');
      // No origin/main yet: nothing to compare with.
      expect(gitCommitRange(dir)).toEqual({ from: 'HEAD', to: 'HEAD' });
      git('update-ref', 'refs/remotes/origin/main', first);
      // On main itself `from` and `to` are the same commit, so nothing is checked.
      const onMain = gitCommitRange(dir);
      expect(out('rev-parse', onMain.from)).toBe(out('rev-parse', onMain.to));
      git('checkout', '-q', '-b', 'feature');
      commit('second');
      commit('third');
      // The branch starts after main's last commit.
      expect(gitCommitRange(dir)).toEqual({ from: first, to: 'HEAD' });
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
