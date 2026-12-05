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

export const tierLabels: Record<string, string> = {
  instant: "Instant",
  light: "Light",
  document: "Document",
  heavy: "Heavy",
  container: "Container",
  gpu: "GPU",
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

export const benefitCopy: Record<string, { name: string; description: string }> = {
  pnl_unlimited: { name: "Unlimited PnL cards", description: "PnL cards and chart images cost no credits" },
  wallet_x2: { name: "Wallet ×2", description: "Double credits for building and decoding transactions and verifying signatures" },
  ton_payout_10k: { name: "TON payouts 10k", description: "10,000 payout recipients a month" },
  zklogin_2k: { name: "zkLogin 2,000 proofs", description: "2,000 Sui proofs a month" },
  tax_report: { name: "Tax report", description: "1 wallet a month" },
  vanity_easy: { name: "Vanity address", description: "1 easy address a month" },
  rate_x2: { name: "Rate limit ×2", description: "Twice the requests per second" },
  rollover_3m: { name: "Keep unused credits 3 months", description: "Unused credits do not expire" },
  x402_no_markup: { name: "x402 at plan price", description: "x402 calls are billed at the plan rate" },
  logs_30d: { name: "30-day logs and retries", description: "Keep logs, webhooks retry automatically" },
  merkle_monthly: { name: "Merkle airdrop", description: "1 run a month, up to 200 thousand rows" },
  priority_queue: { name: "Priority queue", description: "Heavy jobs run first" },
  white_label_cards: { name: "White-label cards", description: "PnL cards with your logo" },
  dedicated_engineer: { name: "Dedicated engineer", description: "Telegram group with an engineer" },
  sla_9999: { name: "99.99% SLA", description: "Uptime commitment with service credits" },
};

export const rarityLabels: Record<string, string> = {
  common: "Common",
  rare: "Rare",
  epic: "Epic",
  legendary: "Legendary",
};

export const rewardCopy: Record<string, string> = {
  credits_pct_3: "+3% credits this month",
  credits_100k: "+100,000 credits",
  pnl_7d: "Free PnL cards for 7 days",
  pdf_200: "200 free PDFs",
  credits_pct_15: "+15% credits this month",
  extra_slot: "+1 perk this month",
  rate_x2_14d: "Rate limit ×2 for 14 days",
  tax_report_1: "1 free tax report",
  credits_pct_50: "+50% credits this month",
  vanity_medium: "1 vanity contract address (medium)",
  merkle_1: "1 free Merkle airdrop",
  priority_30d: "Priority queue for 30 days",
  half_next_month: "50% off next month",
  launch_pack: "Free Launch Pack",
  plan_upgrade_1m: "Next plan up for 1 month",
};

export const guaranteeLabels: Record<string, string> = { rare: "at least one Rare", epic: "at least one Epic" };

export function benefitName(id: string): string {
  return benefitCopy[id]?.name ?? benefits.find((b) => b.id === id)?.name ?? id;
}
export function benefitDescription(id: string): string {
  return benefitCopy[id]?.description ?? benefits.find((b) => b.id === id)?.description ?? "";
}
export function rewardName(id: string): string {
  return rewardCopy[id] ?? rewards.find((r) => r.id === id)?.name ?? id;
}
export function rarityName(id: string): string {
  return rarityLabels[id] ?? rarities.find((r) => r.id === id)?.name ?? id;
}
export function tierName(id: string): string {
  return tierLabels[id] ?? tiers.find((t) => t.id === id)?.label ?? id;
}
export function groupName(id: string): string {
  return groupLabels[id] ?? catalogGroups.find((g) => g.id === id)?.name_vi ?? id;
}
export function chainName(id: string): string {
  return chainLabels[id] ?? id;
}
