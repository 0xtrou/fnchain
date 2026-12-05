"use client";

import type { CSSProperties } from "react";
import { pointerLeave, pointerMove } from "@/lib/fx";

/** Frame colours per rarity: [light, dark, glow]. Draws use the reward rarity, perks use the plan tier. */
const tones: Record<string, [string, string, string]> = {
  common: ["#7d93ab", "#3b4b5d", "rgba(95,115,137,.45)"],
  rare: ["#4f9bff", "#1f4fd0", "rgba(31,111,208,.6)"],
  epic: ["#b07cff", "#6a2fc0", "rgba(124,67,201,.65)"],
  legendary: ["#ffc46b", "#e8650c", "rgba(232,101,12,.75)"],
};
const fallbackTone: [string, string, string] = ["#888", "#444", "rgba(128,128,128,.4)"];

/** Common, rare, epic and legendary get a circle, a diamond, a star and two stars, as on trading cards. */
export function rarityMark(index: number): string {
  return ["●", "◆", "★", "★★"][Math.max(0, Math.min(3, index))] ?? "●";
}

export type GachaCardProps = {
  /** Tier id: common, rare, epic or legendary. Sets the frame colours and effects. */
  tier: string;
  /** Small caps line above the name. */
  stage: string;
  name: string;
  /** SVG path for a 24px icon. */
  icon: string;
  /** Italic strip under the art. */
  kind: string;
  /** Text box under the strip. */
  text: string;
  /** Collector number, as "03/15". */
  no: string;
  mark: string;
  markLabel: string;
  /** Orange selected frame and a check in the art. */
  picked?: boolean;
  /** Dimmed, no pointer effects. */
  dim?: boolean;
};

/** The one trading card of the app: rarity frame, name bar, art window, text box, number and mark. Draws and perks both use it.
 *  Type scales with the card width, so the card is sized by its parent only. */
export function GachaCard({ tier, stage, name, icon, kind, text, no, mark, markLabel, picked, dim }: GachaCardProps) {
  const [c1, c2, glow] = tones[tier] ?? fallbackTone;
  const live = !dim;
  return (
    <div className="gcard">
      <div
        className={`pcard r-${tier}${picked ? " picked" : ""}${dim ? " dim" : ""}`}
        style={{ "--c1": c1, "--c2": c2, "--glow": glow } as CSSProperties}
        onPointerMove={live ? (e) => pointerMove(e, 9) : undefined}
        onPointerLeave={live ? pointerLeave : undefined}
      >
        <div className="gc-in">
          <div className="gc-name">
            <span className="gc-stage">{stage}</span>
            <b>{name}</b>
            <span className="gc-energy" aria-hidden="true">
              <svg viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d={icon} /></svg>
            </span>
          </div>
          <div className="gc-art">
            <svg viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d={icon} /></svg>
            <i className="gc-sparkle" aria-hidden="true" />
            {picked && (
              <span className="gc-check" aria-hidden="true">
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="3" strokeLinecap="round" strokeLinejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg>
              </span>
            )}
          </div>
          <div className="gc-kind">{kind}</div>
          <div className="gc-text">{text}</div>
          <div className="gc-foot">
            <span className="num">{no}</span>
            <span className="gc-mark" aria-label={markLabel}>{mark}</span>
          </div>
        </div>
        <i className="gc-foil" aria-hidden="true" />
        <i className="gc-glare" aria-hidden="true" />
      </div>
    </div>
  );
}
