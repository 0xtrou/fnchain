// One version for the whole app (DEC-057, ADR-039). The source is `version` in the root Cargo.toml
// ([workspace.package]); every package.json, the CLI's src/version.ts and its commands.lock.json carry
// the same number. The internal Odoo console (packages/admin) is not part of it (DEC-058): its addons keep
// Odoo's own 19.0.x.y.z versions.
//   bun scripts/version.ts           print the version and every file that holds it
//   bun scripts/version.ts --check   fail when any file disagrees with Cargo.toml (release gate)
import { existsSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, relative } from 'node:path';

const ROOT = join(import.meta.dir, '..');
const CARGO = join(ROOT, 'Cargo.toml');
const CLI_VERSION = join(ROOT, 'packages/cli/src/version.ts');
const CLI_LOCK = join(ROOT, 'packages/cli/commands.lock.json');
// Internal tools outside the app version (DEC-058).
const INTERNAL = new Set(['admin']);

/** The workspace version in Cargo.toml: the one source. */
export function appVersion(): string {
  const m = /\[workspace\.package\][^[]*?\nversion\s*=\s*"([^"]+)"/.exec(readFileSync(CARGO, 'utf8'));
  if (!m) throw new Error('Cargo.toml has no [workspace.package] version.');
  return m[1]!;
}

function packageFiles(): string[] {
  const dir = join(ROOT, 'packages');
  const files = [join(ROOT, 'package.json')];
  for (const name of readdirSync(dir).sort()) {
    const f = join(dir, name, 'package.json');
    if (existsSync(f) && !INTERNAL.has(name)) files.push(f);
  }
  return files;
}

/** Every place that holds the version, with what it says now. */
export function holders(): { file: string; version: string | null }[] {
  const out = packageFiles().map((file) => ({ file, version: (JSON.parse(readFileSync(file, 'utf8')) as { version?: string }).version ?? null }));
  if (existsSync(CLI_VERSION)) out.push({ file: CLI_VERSION, version: /VERSION = "([^"]+)"/.exec(readFileSync(CLI_VERSION, 'utf8'))?.[1] ?? null });
  if (existsSync(CLI_LOCK)) out.push({ file: CLI_LOCK, version: (JSON.parse(readFileSync(CLI_LOCK, 'utf8')) as { package?: string }).package ?? null });
  return out;
}

export function mismatches(): string[] {
  const v = appVersion();
  return holders()
    .filter((h) => h.version !== v)
    .map((h) => `${relative(ROOT, h.file)} has ${h.version ?? 'no version'}, the app is ${v}`);
}

/** Write one version everywhere. The commands lock only gets its `package` field; its commands are written by the release script. */
export function writeVersion(v: string): string[] {
  const cargo = readFileSync(CARGO, 'utf8').replace(/(\[workspace\.package\][^[]*?\nversion\s*=\s*")[^"]+(")/, `$1${v}$2`);
  writeFileSync(CARGO, cargo);
  const written = [CARGO];
  for (const file of packageFiles()) {
    const pkg = JSON.parse(readFileSync(file, 'utf8')) as Record<string, unknown>;
    const next: Record<string, unknown> = {};
    // Keep key order; put version right after name when it is new.
    for (const [k, val] of Object.entries(pkg)) {
      next[k] = k === 'version' ? v : val;
      if (k === 'name' && !('version' in pkg)) next.version = v;
    }
    writeFileSync(file, `${JSON.stringify(next, null, 2)}\n`);
    written.push(file);
  }
  if (existsSync(CLI_VERSION)) {
    writeFileSync(CLI_VERSION, `// Kept in step with the app version by scripts/release.ts (ADR-039).\nexport const VERSION = "${v}";\n`);
    written.push(CLI_VERSION);
  }
  return written.map((f) => relative(ROOT, f));
}

if (import.meta.main) {
  if (process.argv.includes('--check')) {
    const bad = mismatches();
    if (bad.length) {
      for (const b of bad) console.error(`✗ ${b}`);
      process.exit(1);
    }
    console.log(`one version: ${appVersion()} in ${holders().length + 1} files`);
  } else {
    console.log(appVersion());
    for (const h of holders()) console.log(`  ${relative(ROOT, h.file)}  ${h.version ?? '-'}`);
  }
}
