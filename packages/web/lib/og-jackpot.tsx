// The share card of the free jackpot (/jackpot, DEC-070): the prize ladder in the rarity colours and both pot sizes,
// all from packages/pricing. Same frame and fonts as every other card (lib/og.tsx). It names no rules (ADR-004).
import { ImageResponse } from "next/og";
import { jackpot, rarities } from "./config";
import { OG_SIZE, loadAssets, ogFonts } from "./og";
import { formatNumber } from "./pricing";

/** The prizes from smallest to largest, each with the colour of its rarity. */
export function jackpotLadder(): { credits: number; label: string; color: string; rarity: string }[] {
  const color = (id: string) => rarities.find((r) => r.id === id)?.color ?? "#5f7389";
  return [...jackpot.prizes]
    .sort((a, b) => a.credits - b.credits)
    .map((p) => ({ credits: p.credits, label: formatNumber(p.credits), color: color(p.rarity), rarity: p.rarity }));
}

export const JACKPOT_ALT = "Snapfzz free jackpot: every spin wins free credits";

export async function renderJackpotOg(): Promise<ImageResponse> {
  const { regular, medium, semibold, mono, markUri } = await loadAssets();
  const ladder = jackpotLadder();
  const top = ladder.at(-1)?.credits ?? 0;
  return new ImageResponse(
    (
      <div
        style={{
          width: "100%",
          height: "100%",
          display: "flex",
          flexDirection: "column",
          justifyContent: "space-between",
          padding: "48px 72px",
          background: "#0a0a0a",
          backgroundImage: "radial-gradient(circle at 50% 58%, rgba(255, 153, 0, 0.2) 0%, rgba(255, 153, 0, 0) 52%)",
          color: "#fafafa",
          fontFamily: "Geist",
        }}
      >
        <div style={{ display: "flex", alignItems: "center", gap: 16 }}>
          {/* eslint-disable-next-line @next/next/no-img-element -- ImageResponse draws plain elements, not Next images */}
          <img src={markUri} width={56} height={56} alt="" />
          <div style={{ display: "flex", fontSize: 32, fontWeight: 600, letterSpacing: "-0.02em" }}>Snapfzz</div>
        </div>

        <div style={{ display: "flex", flexDirection: "column", alignItems: "center", gap: 12 }}>
          <div style={{ display: "flex", fontSize: 88, fontWeight: 600, letterSpacing: "-0.04em", lineHeight: 1 }}>Free jackpot</div>
          <div style={{ display: "flex", fontSize: 32, color: "#a1a1a1" }}>Every spin wins free credits</div>
        </div>

        <div style={{ display: "flex", justifyContent: "center", alignItems: "flex-end", gap: 18 }}>
          {ladder.map((p) => {
            const big = p.credits === top;
            return (
              <div
                key={p.credits}
                style={{
                  display: "flex",
                  flexDirection: "column",
                  alignItems: "center",
                  justifyContent: "center",
                  gap: 4,
                  width: big ? 200 : 168,
                  height: big ? 164 : 136,
                  borderRadius: 20,
                  border: `3px solid ${p.color}`,
                  background: "#141414",
                  boxShadow: `0 0 36px ${p.color}55`,
                }}
              >
                <div style={{ display: "flex", fontSize: big ? 60 : 48, fontWeight: 600, letterSpacing: "-0.03em", color: "#fafafa" }}>{p.label}</div>
                <div style={{ display: "flex", fontSize: 20, fontWeight: 500, color: p.color, textTransform: "uppercase", letterSpacing: "0.06em" }}>credits</div>
              </div>
            );
          })}
        </div>

        <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", borderTop: "1px solid #232323", paddingTop: 18, fontSize: 24, color: "#8f8f8f" }}>
          <div style={{ display: "flex" }}>platform.snapfzz.com/jackpot</div>
          <div style={{ display: "flex", gap: 28 }}>
            {jackpot.pots.map((pot) => (
              <div key={pot.id} style={{ display: "flex", gap: 8 }}>
                <div style={{ display: "flex", color: "#d4d4d4", fontWeight: 500 }}>{pot.name} pot</div>
                <div style={{ display: "flex", color: "#ff9900", fontWeight: 600 }}>{`${formatNumber(pot.credits)} credits`}</div>
              </div>
            ))}
          </div>
        </div>
      </div>
    ),
    { ...OG_SIZE, fonts: ogFonts({ regular, medium, semibold, mono }) },
  );
}
