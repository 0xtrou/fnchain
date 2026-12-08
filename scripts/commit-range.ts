// Which commits the release gate checks: commitlint and the CLI scope guard both take this range.
// From the pre-merge-commit hook it is the commits being merged, HEAD to MERGE_HEAD. Run by hand
// on a branch it is everything since the branch left `origin/main`. Before 2026-12-08 a hand run
// compared HEAD with HEAD and checked no commit at all (MEM-063).
import { spawnSync } from 'node:child_process';

export type CommitRange = { from: string; to: string };

export const commitRange = (mergeHead: string, mergeBase: string): CommitRange => {
  if (mergeHead) return { from: 'HEAD', to: mergeHead };
  // Without `origin/main` (a repository that has no such ref) there is nothing to compare with.
  return mergeBase ? { from: mergeBase, to: 'HEAD' } : { from: 'HEAD', to: 'HEAD' };
};

export const gitCommitRange = (cwd: string = process.cwd()): CommitRange => {
  const git = (...args: string[]): string =>
    spawnSync('git', args, { cwd, encoding: 'utf8' }).stdout.trim();
  return commitRange(
    git('rev-parse', '-q', '--verify', 'MERGE_HEAD'),
    git('merge-base', 'origin/main', 'HEAD')
  );
};
