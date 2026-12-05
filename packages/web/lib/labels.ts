// English UI copy keyed by config ids. The config packages stay the source of numbers and ids;
// they carry Vietnamese display names, so the English-first UI (ADR-013) maps ids to short labels here.
import { benefits, catalogGroups, rarities, rewards, tiers } from "./config";

export const chainLabels: Record<string, string> = {
  evm: "EVM",
  solana: "Solana",
  ton: "TON",
  sui: "Sui",
  bitcoin: "Bitcoin",
  multi: "Multi-chain",
};

export const groupLabels: Record<string, string> = {
  tx: "Transactions",
  math: "Trade math",
  acct: "Accounting",
  auth: "Sign-in and crypto",
  viz: "Images and sharing",
  read: "Reading data",
  dist: "Airdrops and distribution",
  dev: "Developer tools",
  vanity: "Vanity addresses",
  sim: "Simulation",
};

export const guaranteeLabels: Record<string, string> = { rare: "at least one Rare", epic: "at least one Epic" };

export function benefitName(id: string): string {
  return benefits.find((b) => b.id === id)?.name ?? id;
}
export function benefitDescription(id: string): string {
  return benefits.find((b) => b.id === id)?.description ?? "";
}
export function rewardName(id: string): string {
  return rewards.find((r) => r.id === id)?.name ?? id;
}
export function rarityName(id: string): string {
  return rarities.find((r) => r.id === id)?.name ?? id;
}
export function tierName(id: string): string {
  return tiers.find((t) => t.id === id)?.label ?? id;
}
export function groupName(id: string): string {
  return groupLabels[id] ?? catalogGroups.find((g) => g.id === id)?.name_vi ?? id;
}
export function chainName(id: string): string {
  return chainLabels[id] ?? id;
}
