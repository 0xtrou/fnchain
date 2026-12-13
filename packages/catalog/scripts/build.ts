// Regenerates packages/catalog/README.md from packages/catalog/apis.json (the source of truth).
// Usage: bun run catalog:build     (write README.md)
//        bun run catalog:check     (exit 1 if README.md is stale; for CI)
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { dirname, join } from 'node:path';

type Chain = 'evm' | 'solana' | 'ton' | 'sui' | 'bitcoin' | 'multi';
type Runtime = 'worker' | 'browser-run' | 'queue-r2' | 'container' | 'local';

interface Group {
  id: string;
  name: string;
  why: string;
  name_vi: string;
  why_vi: string;
}

interface Api {
  id: string;
  endpoint: string;
  name: string;
  name_vi: string;
  chain: Chain;
  io: string;
  io_vi: string;
  group: string;
  volume: number;
  compute: number;
  runtime: Runtime;
  dependencies: string[];
  llm: 'none' | 'optional' | 'multi-provider';
  hard_to_copy: string | null;
  credit_tier: string;
  /** Credits per call as a decimal string ("0.001"), from the tier (ADR-029). `null` when quoted. */
  credits_per_call: string | null;
  versions?: Version[];
  /** Tools that run in the CLI, free and not hosted (DEC-062, ADR-041). */
  local?: { command: string; input: string; output: string; example: string };
}

// ADR-025: each major version is a product with its own tier and dates.
interface Version {
  major: number;
  status: 'beta' | 'stable' | 'deprecated' | 'sunset';
  credit_tier: string;
  released_at: string;
  deprecated_at: string | null;
  sunset_at: string | null;
  /** Runs on the engine host on the VPS instead of the Worker (ADR-045). */
  host?: 'vps';
}

interface Catalog {
  schema_version: number;
  groups: Group[];
  apis: Api[];
}

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const src = join(root, 'apis.json');
const out = join(root, 'README.md');
const { groups, apis } = JSON.parse(readFileSync(src, 'utf8')) as Catalog;

const RUNTIMES: ReadonlySet<string> = new Set(['worker', 'browser-run', 'queue-r2', 'container', 'local']);
const CHAINS: ReadonlySet<string> = new Set(['evm', 'solana', 'ton', 'sui', 'bitcoin', 'multi']);

const errors: string[] = [];
const ids = new Set<string>();
for (const a of apis) {
  if (ids.has(a.id)) errors.push(`duplicate id ${a.id}`);
  ids.add(a.id);
  if (!groups.some((g) => g.id === a.group)) errors.push(`${a.id}: unknown group ${a.group}`);
  if (!RUNTIMES.has(a.runtime)) errors.push(`${a.id}: unknown runtime ${a.runtime}`);
  if ((a.runtime === 'local') !== (a.local !== undefined)) errors.push(`${a.id}: runtime local and the local block go together`);
  if (a.runtime === 'local' && (a.credit_tier !== 'local' || a.credits_per_call !== null || (a.versions ?? []).length > 0)) {
    errors.push(`${a.id}: a local tool uses the local tier, has no credits and no hosted versions`);
  }
  if (a.runtime === 'local' && (!a.local?.command.startsWith('fnchain ') || !a.local.input || !a.local.output || !a.local.example)) {
    errors.push(`${a.id}: local needs command (fnchain …), input, output and example`);
  }
  if (!CHAINS.has(a.chain)) errors.push(`${a.id}: unknown chain ${a.chain}`);
  if (!a.endpoint.startsWith('POST /v1/')) errors.push(`${a.id}: endpoint must start with "POST /v1/"`);
  for (const k of ['volume', 'compute'] as const) {
    if (!(a[k] >= 1 && a[k] <= 5)) errors.push(`${a.id}: ${k} must be 1..5`);
  }
}
const MAX_LIVE = 3;
const NOTICE_DAYS = 90;
const DATE = /^\d{4}-\d{2}-\d{2}$/;
const tierCredits = new Map(
  (JSON.parse(readFileSync(join(root, '../pricing/credit-tiers.json'), 'utf8')) as { tiers: { id: string; credits: string | null }[] }).tiers.map(
    (t) => [t.id, t.credits] as const,
  ),
);
const tiers = new Set(tierCredits.keys());
for (const a of apis) {
  if (tierCredits.has(a.credit_tier) && a.credits_per_call !== tierCredits.get(a.credit_tier)) {
    errors.push(`${a.id}: credits_per_call must be ${JSON.stringify(tierCredits.get(a.credit_tier))}, the ${a.credit_tier} tier price`);
  }
  const vs = a.versions ?? [];
  const majors = vs.map((v) => v.major);
  if (new Set(majors).size !== majors.length) errors.push(`${a.id}: duplicate major version`);
  if (majors.some((m, i) => i > 0 && m <= majors[i - 1]!)) errors.push(`${a.id}: versions must be listed in ascending major order`);
  const live = vs.filter((v) => v.status !== 'sunset');
  if (live.length > MAX_LIVE) errors.push(`${a.id}: ${live.length} live versions; at most ${MAX_LIVE} (ADR-025)`);
  for (const v of vs) {
    const tag = `${a.id}@${v.major}`;
    if (v.host !== undefined && v.host !== 'vps') errors.push(`${tag}: host must be "vps" or absent`);
    if (v.host === 'vps' && a.runtime !== 'worker' && a.runtime !== 'queue-r2') {
      errors.push(`${tag}: host vps is for runtime worker or queue-r2; a container already runs on the VPS`);
    }
    if (!Number.isInteger(v.major) || v.major < 1) errors.push(`${tag}: major must be a positive whole number`);
    if (!['beta', 'stable', 'deprecated', 'sunset'].includes(v.status)) errors.push(`${tag}: unknown status ${v.status}`);
    if (!tiers.has(v.credit_tier)) errors.push(`${tag}: unknown credit_tier ${v.credit_tier}`);
    for (const k of ['released_at', 'deprecated_at', 'sunset_at'] as const) {
      const d = v[k];
      if (d !== null && d !== undefined && !DATE.test(d)) errors.push(`${tag}: ${k} must be YYYY-MM-DD`);
    }
    if ((v.status === 'deprecated' || v.status === 'sunset') && !v.deprecated_at) errors.push(`${tag}: ${v.status} needs deprecated_at`);
    if (v.status === 'sunset' && !v.sunset_at) errors.push(`${tag}: sunset needs sunset_at`);
    if (v.deprecated_at && v.sunset_at) {
      const days = (Date.parse(v.sunset_at) - Date.parse(v.deprecated_at)) / 86_400_000;
      if (days < NOTICE_DAYS) errors.push(`${tag}: sunset_at must be at least ${NOTICE_DAYS} days after deprecated_at`);
    }
  }
}
if (errors.length) {
  console.error(errors.join('\n'));
  process.exit(1);
}

const COMPUTE: Record<number, string> = { 1: '⚡ <5 ms', 2: '🔸 5–100 ms', 3: '🔶 0.1–5 s', 4: '🔥 container', 5: '💎 GPU' };
const dots = (n: number): string => '●'.repeat(n) + '○'.repeat(5 - n);
const cell = (s: string): string => s.replace(/\|/g, '\\|');

let md = `# API catalog

<!-- Generated by packages/catalog/scripts/build.ts from apis.json. Do not edit by hand. -->

Every planned functional API (input → output). [\`apis.json\`](./apis.json) is the source of truth; [\`explorer.html\`](./explorer.html) is the interactive version (sorting, filters, pricing and gacha simulator) — open it in a browser.

| Field | Meaning |
|---|---|
| Volume | Estimated relative market call volume. 5 = billions of calls/month industry-wide, 1 = niche. A judgment, not a measurement. |
| Compute | 1 <5 ms CPU · 2 5–100 ms · 3 0.1–5 s or large files · 4 seconds–minutes in a container · 5 needs GPU |
| Credits | Credits per call from the tier table in [ADR-029](../../governance/adrs/ADR-029-credit-redenominated-to-one-cent.md); one credit is USD 0.01. Local tools run in the CLI and are free. |
| Runtime | \`worker\`, \`browser-run\`, \`queue-r2\`, \`container\`, \`local\` (runs in the CLI, free) |
| Deps | External services besides the Worker. \`LLM\` = at least 2 LLM providers. |
| Hard to copy | Why someone coding with AI on a single provider can't rebuild it in a weekend. |
| Versions | Live major versions and their status ([ADR-025](../../governance/adrs/ADR-025-api-versions-as-products.md)). Each major has its own tier, docs and dates. At most three are live. |

**${apis.length} APIs** · ${apis.filter((a) => a.runtime === 'worker').length} run directly on Workers · ${apis.filter((a) => a.volume >= 4 && a.compute <= 2).length} in the "gold mine" (volume ≥ 4, compute ≤ 2) · ${apis.filter((a) => a.hard_to_copy).length} hard to copy

`;

groups.forEach((g, i) => {
  const list = apis
    .filter((a) => a.group === g.id)
    .sort((a, b) => b.volume - a.volume || a.compute - b.compute);
  md += `## ${i + 1}. ${g.name} (\`${g.id}\`)\n\n${g.why}\n\n`;
  md += '| ID | Endpoint | API | Chain | Input → output | Volume | Compute | Credits | Runtime | Deps | Hard to copy | Versions |\n';
  md += '|---|---|---|---|---|---|---|---|---|---|---|---|\n';
  for (const a of list) {
    const deps = a.dependencies.join(', ') || '—';
    const hard = a.hard_to_copy ? `✅ ${cell(a.hard_to_copy)}` : '—';
    const vers = (a.versions ?? []).filter((v) => v.status !== 'sunset').map((v) => `v${v.major} ${v.status}${v.host ? ` on ${v.host}` : ''}`).join(', ') || '—';
    md += `| \`${a.id}\` | \`${cell(a.endpoint)}\` | ${cell(a.name)} | ${a.chain} | ${cell(a.io)} | ${dots(a.volume)} | ${COMPUTE[a.compute]} | ${a.credits_per_call ?? (a.runtime === 'local' ? 'free (CLI)' : 'quoted')} | ${a.runtime} | ${deps} | ${hard} | ${vers} |\n`;
  }
  md += '\n';
});

if (process.argv.includes('--check')) {
  if (readFileSync(out, 'utf8') !== md) {
    console.error('packages/catalog/README.md is stale; run: bun run catalog:build');
    process.exit(1);
  }
  console.log('catalog up to date');
} else {
  writeFileSync(out, md);
  console.log(`wrote packages/catalog/README.md (${apis.length} apis)`);
}
