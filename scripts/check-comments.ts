// Blocks placeholder comments and unfinished-code markers in code files
// (founder rule, DEC-022). Code is either done or not written.
// Usage:
//   bun scripts/check-comments.ts           every tracked code file (release gate)
//   bun scripts/check-comments.ts --staged  files staged for commit (pre-commit hook)
import { spawnSync } from 'node:child_process';
import { readFileSync, existsSync } from 'node:fs';

const CODE = /\.(rs|ts|tsx|mts|cts|css|scss|toml|sh|sql|ya?ml)$|^\.husky\/[^/]+$/;

// Built from parts so this file does not match itself.
const word = (...parts: string[]): string => parts.join('');
const BANNED: { name: string; re: RegExp }[] = [
  { name: word('TO', 'DO'), re: new RegExp(`\\b${word('TO', 'DO')}\\b`, 'i') },
  { name: word('FIX', 'ME'), re: new RegExp(`\\b${word('FIX', '\\s?', 'ME')}\\b`, 'i') },
  { name: word('X', 'XX'), re: new RegExp(`\\b${word('X', 'XX')}\\b`) },
  { name: word('HA', 'CK'), re: new RegExp(`\\b${word('HA', 'CK')}\\b`) },
  { name: word('T', 'BD'), re: new RegExp(`\\b${word('T', 'BD')}\\b`) },
  { name: word('implement la', 'ter'), re: new RegExp(word('implement', '(ed)?\\s+(it\\s+)?la', 'ter'), 'i') },
  { name: word('fix la', 'ter'), re: new RegExp(word('fix\\s+(this\\s+|it\\s+)?la', 'ter'), 'i') },
  { name: word('for n', 'ow'), re: new RegExp(word('\\bfor\\s+n', 'ow\\b'), 'i') },
  { name: word('to', 'do!()'), re: new RegExp(word('\\bto', 'do!\\s*\\(')) },
  { name: word('unimple', 'mented!()'), re: new RegExp(word('\\bunimple', 'mented!\\s*\\(')) },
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
).split('\n').filter((f) => f && CODE.test(f));

const hits: string[] = [];
for (const file of files) {
  let text: string;
  if (staged) {
    const r = spawnSync('git', ['show', `:${file}`], { encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 });
    if (r.status !== 0) continue;
    text = r.stdout;
  } else {
    if (!existsSync(file)) continue;
    text = readFileSync(file, 'utf8');
  }
  text.split('\n').forEach((line, i) => {
    for (const b of BANNED) {
      if (b.re.test(line)) hits.push(`${file}:${i + 1}: ${b.name}: ${line.trim().slice(0, 120)}`);
    }
  });
}

if (hits.length > 0) {
  console.error('Unfinished-code markers are not allowed. Finish the code or remove the comment:');
  for (const h of hits) console.error(`  ${h}`);
  process.exit(1);
}
console.log(`comments ok: ${files.length} code files`);
