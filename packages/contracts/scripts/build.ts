// Writes packages/contracts/index.json, the list of every contract, ABI, IDL and
// fixture in the package (ADR-051), and checks each meta.json on the way.
//   bun packages/contracts/scripts/build.ts           write index.json
//   bun packages/contracts/scripts/build.ts --check   fail when index.json is stale or a file is wrong
// The Rust crate (packages/contracts/core, build.rs) checks the rest at build time:
// EIP-55 addresses, ABIs that parse, and signatures.json against the ABIs.
import { existsSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const ROOT = join(import.meta.dir, '..');
const INDEX = join(ROOT, 'index.json');
const KINDS = ['contract', 'interface', 'predeploy', 'library'] as const;
// Folders under evm/ that are not contracts.
const NOT_CONTRACTS = new Set(['fixtures']);

type Meta = {
  id: string;
  name: string;
  kind: (typeof KINDS)[number];
  standard: string | null;
  version: string;
  addresses: Record<string, string>;
  addresses_from: string | null;
  abi_from: string | null;
  source_url: string;
  licence: string;
  used_by: string[];
};

export type IndexEntry = {
  chain: string;
  id: string;
  name: string;
  kind: Meta['kind'];
  standard: string | null;
  version: string;
  chains: string[];
  abi: string | null;
  meta: string;
  sources: string[];
  licence: string;
  used_by: string[];
};

export type Fixture = { chain: string; name: string; file: string; language: 'solidity' | 'vyper' };

const errors: string[] = [];
const fail = (msg: string): void => {
  errors.push(msg);
};
const dirs = (p: string): string[] =>
  existsSync(p) ? readdirSync(p).filter((d) => statSync(join(p, d)).isDirectory()).sort() : [];
const readJson = (p: string): unknown => JSON.parse(readFileSync(p, 'utf8'));
const isStr = (v: unknown): v is string => typeof v === 'string' && v.length > 0;

function checkMeta(where: string, folder: string, m: Partial<Meta>, hasAbi: boolean): void {
  if (m.id !== folder) fail(`${where}: id must be "${folder}"`);
  for (const k of ['name', 'version', 'source_url', 'licence'] as const) {
    if (!isStr(m[k])) fail(`${where}: ${k} must be a non-empty string`);
  }
  if (!KINDS.includes(m.kind as Meta['kind'])) fail(`${where}: kind must be one of ${KINDS.join(', ')}`);
  if (!(m.standard === null || isStr(m.standard))) fail(`${where}: standard must be a string or null`);
  if (!Array.isArray(m.used_by)) fail(`${where}: used_by must be an array of API ids`);
  const addresses = m.addresses ?? {};
  for (const [k, v] of Object.entries(addresses)) {
    if (!(k === '*' || /^\d+$/.test(k))) fail(`${where}: address key ${k} must be a chain id or "*"`);
    if (!/^0x[0-9a-fA-F]{40}$/.test(v)) fail(`${where}: address ${v} is not 0x and 40 hex digits`);
  }
  if (Object.keys(addresses).length > 0 && !isStr(m.addresses_from)) fail(`${where}: addresses need addresses_from`);
  if (hasAbi !== isStr(m.abi_from)) fail(`${where}: abi_from is set exactly when abi.json exists`);
}

function evmContracts(): IndexEntry[] {
  const out: IndexEntry[] = [];
  for (const folder of dirs(join(ROOT, 'evm'))) {
    if (NOT_CONTRACTS.has(folder)) continue;
    const base = `evm/${folder}`;
    const metaPath = join(ROOT, base, 'meta.json');
    if (!existsSync(metaPath)) {
      fail(`${base}: missing meta.json`);
      continue;
    }
    const m = readJson(metaPath) as Meta;
    const hasAbi = existsSync(join(ROOT, base, 'abi.json'));
    if (hasAbi && !Array.isArray(readJson(join(ROOT, base, 'abi.json')))) fail(`${base}/abi.json: must be a JSON array`);
    checkMeta(`${base}/meta.json`, folder, m, hasAbi);
    const sourceDir = join(ROOT, base, 'source');
    out.push({
      chain: 'evm',
      id: m.id,
      name: m.name,
      kind: m.kind,
      standard: m.standard,
      version: m.version,
      chains: Object.keys(m.addresses ?? {}).sort((a, b) => (a === '*' ? -1 : b === '*' ? 1 : Number(a) - Number(b))),
      abi: hasAbi ? `${base}/abi.json` : null,
      meta: `${base}/meta.json`,
      sources: existsSync(sourceDir) ? readdirSync(sourceDir).sort().map((f) => `${base}/source/${f}`) : [],
      licence: m.licence,
      used_by: m.used_by,
    });
  }
  return out;
}

function evmFixtures(): Fixture[] {
  const dir = join(ROOT, 'evm/fixtures/contracts');
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter((f) => f.endsWith('.sol') || f.endsWith('.vy'))
    .sort()
    .map((f) => ({
      chain: 'evm',
      name: f.replace(/\.(sol|vy)$/, ''),
      file: `evm/fixtures/contracts/${f}`,
      language: f.endsWith('.vy') ? ('vyper' as const) : ('solidity' as const),
    }));
}

function signatureSources(contracts: IndexEntry[]): void {
  const path = join(ROOT, 'evm/signatures.json');
  const doc = readJson(path) as {
    sources: Record<string, string>;
    functions: { from: string }[];
    events: { from: string }[];
    storage_slots: { from: string }[];
  };
  const ids = new Set(contracts.map((c) => c.id));
  for (const e of [...doc.functions, ...doc.events, ...doc.storage_slots]) {
    if (!ids.has(e.from) && !(e.from in doc.sources)) fail(`evm/signatures.json: from "${e.from}" is neither a contract folder nor a source`);
  }
}

export function build(): string {
  const contracts = evmContracts();
  signatureSources(contracts);
  const index = {
    description: 'Generated by `bun run contracts:build` from the folders in packages/contracts (ADR-051). Do not edit.',
    contracts,
    signatures: 'evm/signatures.json',
    fixtures: {
      description: 'Test-only contracts we wrote. Never deployed to a public chain.',
      foundry: 'evm/fixtures/foundry.toml',
      contracts: evmFixtures(),
    },
  };
  return `${JSON.stringify(index, null, 2)}\n`;
}

if (import.meta.main) {
  const text = build();
  if (errors.length > 0) {
    console.error(`packages/contracts has ${errors.length} problem(s):`);
    for (const e of errors) console.error(`  ${e}`);
    process.exit(1);
  }
  if (process.argv.includes('--check')) {
    const current = existsSync(INDEX) ? readFileSync(INDEX, 'utf8') : '';
    if (current !== text) {
      console.error('packages/contracts/index.json is stale. Run `bun run contracts:build`.');
      process.exit(1);
    }
    console.log('contracts ok: index.json matches the package');
  } else {
    writeFileSync(INDEX, text);
    console.log('wrote packages/contracts/index.json');
  }
}
