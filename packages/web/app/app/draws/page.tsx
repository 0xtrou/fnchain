import type { Metadata } from "next";
import { DrawsExperience, type RarityView, type TileView } from "@/components/DrawsExperience";
import { withSession } from "@/lib/api";
import { rarities, rewards } from "@/lib/config";
import { guaranteeLabels, rarityName, rewardName } from "@/lib/labels";

export const metadata: Metadata = { title: "Draws" };

// Rarity colours for the dark board: [light, dark, glow].
const palette: Record<string, [string, string, string]> = {
  common: ["#7d93ab", "#3b4b5d", "rgba(95,115,137,.45)"],
  rare: ["#4f9bff", "#1f4fd0", "rgba(31,111,208,.6)"],
  epic: ["#b07cff", "#6a2fc0", "rgba(124,67,201,.65)"],
  legendary: ["#ffc46b", "#e8650c", "rgba(232,101,12,.75)"],
};
const iconFor: Record<string, string> = {
  credits_pct_3: "M5 19 19 5M7 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm10 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z",
  credits_100k: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4v10M9 9.5c0-1 1.3-1.8 3-1.8s3 .8 3 1.8-1.3 1.6-3 1.6-3 .8-3 1.9 1.3 1.8 3 1.8 3-.8 3-1.8",
  pdf_200: "M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h5",
  pnl_7d: "M4 19V9M10 19V5M16 19v-8M22 19H2",
  credits_pct_15: "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4v10M9 9.5c0-1 1.3-1.8 3-1.8s3 .8 3 1.8-1.3 1.6-3 1.6-3 .8-3 1.9 1.3 1.8 3 1.8 3-.8 3-1.8",
  extra_slot: "M12 5v14M5 12h14",
  rate_x2_14d: "M13 2 4 14h7l-1 8 9-12h-7l1-8Z",
  tax_report_1: "M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h5",
  credits_pct_50: "M6 4h12l3 5-9 11L3 9l3-5ZM3 9h18M12 20 9 9l3-5 3 5-3 11",
  vanity_medium: "M4 11h16v9H4zM3 7h18v4H3zM12 7v13M12 7c-2-4-6-3-5 0M12 7c2-4 6-3 5 0",
  merkle_1: "M4 11h16v9H4zM3 7h18v4H3zM12 7v13M12 7c-2-4-6-3-5 0M12 7c2-4 6-3 5 0",
  priority_30d: "M13 2 4 14h7l-1 8 9-12h-7l1-8Z",
  half_next_month: "M3 8l4 4 5-7 5 7 4-4-2 11H5L3 8Z",
  launch_pack: "M5 15c-1 2-1 4-1 4s2 0 4-1M9 15l-3-3c1-5 6-9 13-9 0 7-4 12-9 13l-1-1Zm6-6a1.5 1.5 0 1 0 0-.1",
  plan_upgrade_1m: "M12 19V5M6 11l6-6 6 6",
};

const kindOf: Record<string, string> = {
  credits_pct: "Credits",
  credits_flat: "Credits",
  benefit_trial: "Perk trial",
  benefit_slot: "Perk slot",
  free_calls: "Free calls",
  free_jobs: "Free job",
  discount_next_invoice: "Discount",
  bundle: "Bundle",
  plan_upgrade: "Upgrade",
};

export default async function DrawsPage() {
  const { billing, history } = await withSession(async (api, t) => {
    const [billing, history] = await Promise.all([api.billing(t), api.drawHistory(t)]);
    return { billing, history };
  }, "/app/draws");

  const rarityViews: RarityView[] = rarities.map((r) => {
    const p = palette[r.id] ?? ["#888", "#444", "rgba(128,128,128,.4)"];
    return { id: r.id, name: rarityName(r.id), weight: r.weight, color: r.color, from: p[0], to: p[1], glow: p[2] };
  });
  // Rarer rewards get wider tiles. Config order is kept.
  const tiles: TileView[] = rewards.map((r, i) => ({
    id: r.id,
    name: rewardName(r.id),
    rarity: r.rarity,
    rarityLabel: rarityName(r.rarity),
    span: r.rarity === "legendary" || r.rarity === "epic" || (r.rarity === "rare" && r.id.startsWith("credits")) ? 2 : 1,
    icon: iconFor[r.id] ?? "M12 5v14M5 12h14",
    kind: kindOf[String(r.effect.type)] ?? "Reward",
    no: i + 1,
    total: rewards.length,
  }));
  const g = billing.draws.guarantee;
  const named = history.pulls.map((p) => ({ ...p, rarityLabel: rarityName(p.rarity), rewardName: rewardName(p.reward.id) }));

  return (
    <DrawsExperience
      tiles={tiles}
      rarities={rarityViews}
      initial={billing.draws}
      guaranteeLabel={g ? (guaranteeLabels[g] ?? g) : null}
      history={named}
      maxBatch={10}
    />
  );
}
