// What is live and what is planned, derived from packages/catalog/apis.json (ADR-010, ADR-025).
// An API is live when one of its versions has been released and is not sunset. Every other entry is planned.
// Public copy takes its numbers from here, never from the size of the catalog.
import apisJson from "@snapfzz-api/catalog/apis.json";
import { chainLabels } from "./labels";
import { evmMainnets, evmTestnets, type EvmNetwork } from "./networks";

type VersionEntry = { major: number; status: string; released_at: string; sunset_at: string | null };
type CatalogApi = { id: string; chain: string; versions?: VersionEntry[] };

const apis = apisJson.apis as CatalogApi[];

/** Chains in the order the site shows them. "multi" holds the chain-agnostic APIs and is not a chain. */
export const CHAIN_ORDER = ["evm", "solana", "ton", "sui", "bitcoin"] as const;

const today = (now: Date) => now.toISOString().slice(0, 10);

export function isLive(api: CatalogApi, now = new Date()): boolean {
  return (api.versions ?? []).some((v) => v.status !== "sunset" && v.released_at <= today(now));
}

export type ChainStat = {
  id: string;
  name: string;
  live: number;
  planned: number;
  total: number;
  status: "live" | "in-progress";
  mainnets: EvmNetwork[];
  testnets: EvmNetwork[];
};

export type CatalogStats = {
  chains: ChainStat[];
  liveChains: ChainStat[];
  buildingChains: ChainStat[];
  live: number;
  planned: number;
  total: number;
  /** Chain-agnostic APIs (`multi.*`). They are planned until one has a released version. */
  multi: { live: number; planned: number };
  liveIds: string[];
};

export function catalogStats(now = new Date()): CatalogStats {
  const stat = (id: string): ChainStat => {
    const own = apis.filter((a) => a.chain === id);
    const live = own.filter((a) => isLive(a, now)).length;
    return {
      id,
      name: chainLabels[id] ?? id,
      live,
      planned: own.length - live,
      total: own.length,
      status: live > 0 ? "live" : "in-progress",
      mainnets: id === "evm" ? evmMainnets : [],
      testnets: id === "evm" ? evmTestnets : [],
    };
  };
  const chains = CHAIN_ORDER.map(stat);
  const multiApis = apis.filter((a) => a.chain === "multi");
  const multiLive = multiApis.filter((a) => isLive(a, now)).length;
  const live = apis.filter((a) => isLive(a, now));
  return {
    chains,
    liveChains: chains.filter((c) => c.status === "live"),
    buildingChains: chains.filter((c) => c.status === "in-progress"),
    live: live.length,
    planned: apis.length - live.length,
    total: apis.length,
    multi: { live: multiLive, planned: multiApis.length - multiLive },
    liveIds: live.map((a) => a.id),
  };
}

export function isLiveId(id: string, now = new Date()): boolean {
  const api = apis.find((a) => a.id === id);
  return api ? isLive(api, now) : false;
}

/** "EVM", "EVM and Solana", "EVM, Solana and TON". */
export function joinNames(names: string[]): string {
  if (names.length <= 1) return names.join("");
  return `${names.slice(0, -1).join(", ")} and ${names[names.length - 1]}`;
}

const WORDS = ["zero", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
/** Small counts as words in running text ("four more chains"), larger ones as digits. */
export function countWord(n: number): string {
  return WORDS[n] ?? String(n);
}
