// Public RPC directory (DEC-064): finds free, keyless, non-archival endpoints for every network Snapfzz
// serves, checks each one for real, and writes packages/catalog/rpc/<chain>.json.
//   bun scripts/rpc-probe.ts            probe and write the files
//   bun scripts/rpc-probe.ts --dry      probe and print, write nothing
// Candidates come from chainlist (https://chainid.network/chains.json) plus the well-known public hosts
// below. An endpoint is kept only when it answers with the right chain and stays near the chain head.
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pretty } from './rpc-json';

const ROOT = join(import.meta.dir, '..');
const OUT = join(ROOT, 'packages/catalog/rpc');
const TIMEOUT_MS = 8000;
const MAX_LAG = 30; // blocks (EVM) or slots/checkpoints behind the best endpoint
const DRY = process.argv.includes('--dry');

// The EVM networks the code serves (packages/shared/core/src/networks.rs).
const EVM: Record<number, { name: string; extra: string[] }> = {
  1: { name: 'Ethereum', extra: ['ethereum-rpc.publicnode.com', 'eth.drpc.org', 'eth.llamarpc.com', '1rpc.io/eth', 'cloudflare-eth.com'] },
  10: { name: 'OP Mainnet', extra: ['optimism-rpc.publicnode.com', 'optimism.drpc.org', 'mainnet.optimism.io', '1rpc.io/op'] },
  56: { name: 'BNB Smart Chain', extra: ['bsc-rpc.publicnode.com', 'bsc.drpc.org', 'bsc-dataseed.bnbchain.org', '1rpc.io/bnb'] },
  100: { name: 'Gnosis', extra: ['gnosis-rpc.publicnode.com', 'gnosis.drpc.org', 'rpc.gnosischain.com', '1rpc.io/gnosis'] },
  137: { name: 'Polygon', extra: ['polygon-bor-rpc.publicnode.com', 'polygon.drpc.org', 'polygon-rpc.com', '1rpc.io/matic'] },
  324: { name: 'zkSync Era', extra: ['zksync.drpc.org', 'mainnet.era.zksync.io', '1rpc.io/zksync2-era'] },
  8453: { name: 'Base', extra: ['base-rpc.publicnode.com', 'base.drpc.org', 'mainnet.base.org', '1rpc.io/base'] },
  42161: { name: 'Arbitrum One', extra: ['arbitrum-one-rpc.publicnode.com', 'arbitrum.drpc.org', 'arb1.arbitrum.io/rpc', '1rpc.io/arb'] },
  43114: { name: 'Avalanche C-Chain', extra: ['avalanche-c-chain-rpc.publicnode.com', 'avalanche.drpc.org', 'api.avax.network/ext/bc/C/rpc', '1rpc.io/avax/c'] },
  59144: { name: 'Linea', extra: ['linea-rpc.publicnode.com', 'linea.drpc.org', 'rpc.linea.build', '1rpc.io/linea'] },
  81457: { name: 'Blast', extra: ['blast-rpc.publicnode.com', 'blast.drpc.org', 'rpc.blast.io'] },
  84532: { name: 'Base Sepolia', extra: ['base-sepolia-rpc.publicnode.com', 'base-sepolia.drpc.org', 'sepolia.base.org'] },
  421614: { name: 'Arbitrum Sepolia', extra: ['arbitrum-sepolia-rpc.publicnode.com', 'arbitrum-sepolia.drpc.org', 'sepolia-rollup.arbitrum.io/rpc'] },
  534352: { name: 'Scroll', extra: ['scroll-rpc.publicnode.com', 'scroll.drpc.org', 'rpc.scroll.io', '1rpc.io/scroll'] },
  11155111: { name: 'Ethereum Sepolia', extra: ['ethereum-sepolia-rpc.publicnode.com', 'sepolia.drpc.org', 'rpc.sepolia.org', '1rpc.io/sepolia'] },
};

type Other = { network: string; name: string; kind: 'solana' | 'sui-graphql' | 'ton' | 'bitcoin-rpc' | 'esplora'; urls: string[] };
const OTHERS: Other[] = [
  { network: 'solana:mainnet', name: 'Solana', kind: 'solana', urls: ['https://api.mainnet-beta.solana.com', 'https://solana-rpc.publicnode.com', 'https://solana.drpc.org'] },
  { network: 'solana:devnet', name: 'Solana Devnet', kind: 'solana', urls: ['https://api.devnet.solana.com', 'https://solana-devnet.drpc.org'] },
  // Sui retired JSON-RPC on public fullnodes; GraphQL is the public read API.
  { network: 'sui:mainnet', name: 'Sui (GraphQL)', kind: 'sui-graphql', urls: ['https://graphql.mainnet.sui.io/graphql', 'https://sui-mainnet.mystenlabs.com/graphql'] },
  { network: 'sui:testnet', name: 'Sui Testnet (GraphQL)', kind: 'sui-graphql', urls: ['https://graphql.testnet.sui.io/graphql', 'https://sui-testnet.mystenlabs.com/graphql'] },
  { network: 'ton:mainnet', name: 'TON', kind: 'ton', urls: ['https://toncenter.com/api/v2/jsonRPC', 'https://ton-rpc.publicnode.com/api/v2/jsonRPC'] },
  { network: 'ton:testnet', name: 'TON Testnet', kind: 'ton', urls: ['https://testnet.toncenter.com/api/v2/jsonRPC'] },
  { network: 'bitcoin:mainnet', name: 'Bitcoin (JSON-RPC)', kind: 'bitcoin-rpc', urls: ['https://bitcoin-rpc.publicnode.com', 'https://bitcoin.drpc.org'] },
  { network: 'bitcoin:mainnet', name: 'Bitcoin (Esplora REST)', kind: 'esplora', urls: ['https://mempool.space/api', 'https://blockstream.info/api'] },
  { network: 'bitcoin:testnet4', name: 'Bitcoin testnet4 (Esplora REST)', kind: 'esplora', urls: ['https://mempool.space/testnet4/api'] },
];

async function post(url: string, body: unknown): Promise<{ ok: boolean; json?: any; ms: number; status?: number }> {
  const t = performance.now();
  try {
    const r = await fetch(url, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body), signal: AbortSignal.timeout(TIMEOUT_MS) });
    const ms = Math.round(performance.now() - t);
    if (!r.ok) return { ok: false, ms, status: r.status };
    return { ok: true, json: await r.json(), ms };
  } catch {
    return { ok: false, ms: Math.round(performance.now() - t) };
  }
}
async function get(url: string): Promise<{ ok: boolean; text?: string; ms: number }> {
  const t = performance.now();
  try {
    const r = await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
    return { ok: r.ok, text: r.ok ? await r.text() : undefined, ms: Math.round(performance.now() - t) };
  } catch {
    return { ok: false, ms: Math.round(performance.now() - t) };
  }
}
const rpc = (method: string, params: unknown[] = [], id = 1) => ({ jsonrpc: '2.0', id, method, params });
const hex = (n: number) => `0x${n.toString(16)}`;

async function pool<T, R>(items: T[], n: number, fn: (t: T) => Promise<R>): Promise<R[]> {
  const out: R[] = new Array(items.length);
  let i = 0;
  await Promise.all(Array.from({ length: n }, async () => {
    while (i < items.length) {
      const k = i++;
      out[k] = await fn(items[k]!);
    }
  }));
  return out;
}

type EvmResult = { url: string; head: number; latency_ms: number; batch: boolean; eth_call: boolean; eth_getProof: boolean; eth_getLogs_max_range: number };

async function probeEvm(chainId: number, url: string): Promise<EvmResult | null> {
  const id = await post(url, rpc('eth_chainId'));
  if (!id.ok || typeof id.json?.result !== 'string' || Number.parseInt(id.json.result, 16) !== chainId) return null;
  const bn = await post(url, rpc('eth_blockNumber'));
  if (!bn.ok || typeof bn.json?.result !== 'string') return null;
  const head = Number.parseInt(bn.json.result, 16);
  const latency_ms = Math.round((id.ms + bn.ms) / 2);
  const batch = await post(url, [rpc('eth_chainId', [], 1), rpc('eth_blockNumber', [], 2)]);
  const call = await post(url, rpc('eth_getBalance', ['0x0000000000000000000000000000000000000000', 'latest']));
  const proof = await post(url, rpc('eth_getProof', ['0x0000000000000000000000000000000000000000', [], 'latest']));
  let maxRange = 0;
  for (const range of [10, 100, 1000, 5000]) {
    const r = await post(url, rpc('eth_getLogs', [{ fromBlock: hex(Math.max(0, head - range + 1)), toBlock: hex(head), topics: ['0xddf252ad1be2c89b69c2b068fc378daa952ba7f163c4a11628f55a4df523b3ef'] }]));
    if (r.ok && Array.isArray(r.json?.result)) maxRange = range;
    else break;
  }
  return {
    url,
    head,
    latency_ms,
    batch: batch.ok && Array.isArray(batch.json) && batch.json.length === 2,
    eth_call: call.ok && typeof call.json?.result === 'string',
    eth_getProof: proof.ok && typeof proof.json?.result?.accountProof === 'object',
    eth_getLogs_max_range: maxRange,
  };
}

async function evmCandidates(): Promise<Map<number, string[]>> {
  const map = new Map<number, string[]>();
  const res = await fetch('https://chainid.network/chains.json', { signal: AbortSignal.timeout(30000) });
  const chains = (await res.json()) as { chainId: number; rpc?: string[] }[];
  for (const [idStr, cfg] of Object.entries(EVM)) {
    const id = Number(idStr);
    const fromList = chains.find((c) => c.chainId === id)?.rpc ?? [];
    const urls = [...fromList, ...cfg.extra.map((h) => `https://${h}`)]
      .filter((u) => u.startsWith('https://') && !u.includes('${') && !/api[_-]?key/i.test(u))
      .map((u) => u.replace(/\/$/, ''));
    map.set(id, [...new Set(urls)]);
  }
  return map;
}

type OtherResult = { url: string; head: number; latency_ms: number; methods: string[] };

async function probeOther(o: Other, url: string): Promise<OtherResult | null> {
  if (o.kind === 'solana') {
    const v = await post(url, rpc('getVersion'));
    const s = await post(url, rpc('getSlot'));
    const g = await post(url, rpc('getGenesisHash'));
    const genesis = { 'solana:mainnet': '5eykt4UsFv8P8NJdTREpY1vzqKqZKvdpKuc147dw2N9d', 'solana:devnet': 'EtWTRABZaYq6iMfeYKouRu166VU2xqa1wcaWoxPkrZBG' }[o.network];
    if (!v.ok || typeof s.json?.result !== 'number' || g.json?.result !== genesis) return null;
    return { url, head: s.json.result, latency_ms: s.ms, methods: ['getVersion', 'getSlot', 'getGenesisHash'] };
  }
  if (o.kind === 'sui-graphql') {
    const q = await post(url, { query: '{ chainIdentifier checkpoint { sequenceNumber } }' });
    // GraphQL reports the genesis checkpoint digest (base58), not the short JSON-RPC id.
    const want = { 'sui:mainnet': '4btiuiMPvEENsttpZC7CZ53DruC3MAgfznDbASZ7DR6S', 'sui:testnet': '69WiPg3DAQiwdxfncX6wYQ2siKwAe6L9BZthQea3JNMD' }[o.network];
    const seq = q.json?.data?.checkpoint?.sequenceNumber;
    if (q.json?.data?.chainIdentifier !== want || seq === undefined) return null;
    return { url, head: Number(seq), latency_ms: q.ms, methods: ['graphql: chainIdentifier, checkpoint'] };
  }
  if (o.kind === 'ton') {
    const m = await post(url, rpc('getMasterchainInfo'));
    const last = m.json?.result?.last;
    if (!m.ok || typeof last?.seqno !== 'number') return null;
    const testnet = o.network === 'ton:testnet';
    if ((last.workchain !== -1) || (testnet ? !url.includes('testnet') : url.includes('testnet'))) return null;
    return { url, head: last.seqno, latency_ms: m.ms, methods: ['getMasterchainInfo'] };
  }
  if (o.kind === 'bitcoin-rpc') {
    const info = await post(url, rpc('getblockchaininfo'));
    const chain = info.json?.result?.chain;
    if (chain !== 'main' || typeof info.json?.result?.blocks !== 'number') return null;
    return { url, head: info.json.result.blocks, latency_ms: info.ms, methods: ['getblockchaininfo'] };
  }
  const tip = await get(`${url}/blocks/tip/height`);
  const n = Number(tip.text);
  if (!tip.ok || !Number.isFinite(n) || n <= 0) return null;
  return { url, head: n, latency_ms: tip.ms, methods: ['GET /blocks/tip/height'] };
}

const keepFresh = <T extends { head: number }>(rs: T[]) => {
  const best = Math.max(...rs.map((r) => r.head));
  return rs.filter((r) => best - r.head <= MAX_LAG);
};

async function main() {
  const checked_at = new Date().toISOString();
  const evm: Record<string, unknown> = {};
  const cands = await evmCandidates();
  for (const [id, urls] of cands) {
    const rs = (await pool(urls, 12, (u) => probeEvm(id, u))).filter((r): r is EvmResult => r !== null);
    const fresh = keepFresh(rs).sort((a, b) => Number(b.eth_getProof) - Number(a.eth_getProof) || b.eth_getLogs_max_range - a.eth_getLogs_max_range || a.latency_ms - b.latency_ms);
    console.log(`evm:${id} ${EVM[id]!.name}: ${fresh.length} of ${urls.length} usable`);
    // The flags measured here only rank the endpoints; scripts/rpc-provider-test.ts writes the capability flags.
    evm[String(id)] = { network: `evm:${id}`, name: EVM[id]!.name, endpoints: fresh.map(({ url, latency_ms }) => ({ url, latency_ms })) };
  }
  const others: Record<string, { network: string; name: string; kind: string; endpoints: unknown[] }[]> = {};
  for (const o of OTHERS) {
    const rs = (await pool(o.urls, 6, (u) => probeOther(o, u))).filter((r): r is OtherResult => r !== null);
    const fresh = keepFresh(rs).sort((a, b) => a.latency_ms - b.latency_ms);
    console.log(`${o.network} ${o.name}: ${fresh.length} of ${o.urls.length} usable`);
    const chain = o.network.split(':')[0]!;
    (others[chain] ??= []).push({ network: o.network, name: o.name, kind: o.kind, endpoints: fresh.map(({ head: _h, ...r }) => r) });
  }
  if (DRY) return;
  mkdirSync(OUT, { recursive: true });
  // `supports` flags come from scripts/rpc-provider-test.ts; keep the ones already measured for an endpoint
  // that is still listed. A new endpoint has none until that test runs.
  const keepSupports = (file: string, nets: { endpoints: unknown[] }[]) => {
    const path = join(OUT, file);
    if (!existsSync(path)) return;
    const old = JSON.parse(readFileSync(path, 'utf8')) as { networks: unknown };
    const known = new Map<string, unknown>();
    const oldNets = Array.isArray(old.networks) ? old.networks : Object.values(old.networks as object);
    for (const n of oldNets as { endpoints: { url: string; supports?: unknown }[] }[])
      for (const e of n.endpoints) if (e.supports) known.set(e.url, e.supports);
    for (const n of nets) for (const e of n.endpoints as { url: string; supports?: unknown }[]) if (known.has(e.url)) e.supports = known.get(e.url);
  };
  keepSupports('evm.json', Object.values(evm) as { endpoints: unknown[] }[]);
  for (const [chain, nets] of Object.entries(others)) keepSupports(`${chain}.json`, nets);
  const header = { $comment: 'Free, keyless, non-archival public RPC endpoints, found by scripts/rpc-probe.ts (DEC-064); `supports` is measured by scripts/rpc-provider-test.ts (bun run rpc:test). A Worker secret RPC_<NETWORK> takes precedence; these are the default with failover in the listed order, filtered by capability (packages/shared/edge/src/rpc.rs).', checked_at };
  writeFileSync(join(OUT, 'evm.json'), pretty({ ...header, networks: evm }));
  for (const [chain, nets] of Object.entries(others)) writeFileSync(join(OUT, `${chain}.json`), pretty({ ...header, networks: nets }));
  console.log(`wrote ${1 + Object.keys(others).length} files to packages/catalog/rpc`);
}

await main();
