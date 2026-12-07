// The motion and palette family of a rarity card (components/RarityCard.tsx). Pure, so tests cover it.

/** One rarity as a card draws it: config id, name, colour and rank (0 for the most common). */
export type Tone = { id: string; name: string; color: string; rank: number };

const FX = ["common", "uncommon", "rare", "epic", "legendary"];
/** The motion and palette family: the rarity id when it has one, else by rank (four ranks skip uncommon). */
export function fxOf(tone: Tone, ranks = 4): string {
  if (FX.includes(tone.id)) return tone.id;
  const scaled = ranks <= 4 ? [0, 2, 3, 4][tone.rank] : tone.rank;
  return FX[Math.max(0, Math.min(4, scaled ?? 0))] ?? "common";
}
