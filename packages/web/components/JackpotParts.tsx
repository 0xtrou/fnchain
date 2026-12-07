"use client";

// Drawn parts of the free jackpot page (DEC-070): the pot cards, the rarity badges of the win cards and
// small icons; the prize cards are RarityCard. Everything is CSS and inline SVG; colours come from the rarity config.
import type { CSSProperties } from "react";
import { useCountUp } from "@/lib/fx";
import { creditsText, potPercent } from "@/lib/jackpot";
import type { Tone } from "./RarityCard";

const tint = (color: string): CSSProperties => ({ "--c": color }) as CSSProperties;

const PERSON = "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8Zm-7 8c0-3.3 3.1-5.5 7-5.5s7 2.2 7 5.5";
const ROBOT = "M12 4v3M6 9.5A2.5 2.5 0 0 1 8.5 7h7A2.5 2.5 0 0 1 18 9.5V17a2 2 0 0 1-2 2H8a2 2 0 0 1-2-2zM9.5 12.5v1M14.5 12.5v1M10 16h4M3.5 12v3M20.5 12v3";

export function Icon({ d, className }: { d: string; className?: string }) {
  return (
    <svg className={className} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d={d} />
    </svg>
  );
}

export function CrownIcon() {
  return (
    <svg className="jp-crown" viewBox="0 0 24 24" aria-hidden="true">
      <path d="M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5z" fill="currentColor" />
    </svg>
  );
}

export const SPIN_ICON = "M20 11a8 8 0 0 0-14.3-4.9L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.9L20 16m0 4v-4h-4";
export const CLOCK_ICON = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18Zm0-13v4.5l3 2";
export const BOLT_ICON = "M13 2 4 14h7l-1 8 9-12h-7z";
export const TERMINAL_ICON = "m5 8 4 4-4 4M12 17h7";
export const COPY_ICON = "M9 9h10v10H9zM5 15V5h10";
export const SIGNAL_ICON = "M12 12h.01M8.5 15.5a5 5 0 0 1 0-7M15.5 8.5a5 5 0 0 1 0 7M5.6 18.4a9 9 0 0 1 0-12.8M18.4 5.6a9 9 0 0 1 0 12.8";

/** The small spark beside the title. */
export function Spark() {
  return (
    <svg className="jp-spark" viewBox="0 0 40 40" fill="none" stroke="currentColor" strokeWidth="3.2" strokeLinecap="round" aria-hidden="true">
      <path d="M8 4l3 9M20 12l11-8M22 26l12-1" />
    </svg>
  );
}

/** A pot as a card: icon, name, what is left, a bar and the percentage. */
export function PotCard({ id, name, remaining, total, mine }: { id: string; name: string; remaining: number; total: number; mine: boolean }) {
  const left = useCountUp(Math.round(remaining / 1000));
  const pct = potPercent(remaining, total);
  return (
    <section className={`jp-pot jp-pot-${id}`} aria-label={`${name} pot`}>
      <h2><span className="jp-pot-icon"><Icon d={id === "agent" ? ROBOT : PERSON} /></span>{name}{mine && <span className="jp-mine">Your pot</span>}</h2>
      <p className="num">{remaining > 0 ? `${left.toLocaleString("en-US")} of ${Math.round(total / 1000).toLocaleString("en-US")} left` : "Empty"}</p>
      <div className="jp-bar-row">
        <div className={`pity-track${pct > 0 && pct < 15 ? " near" : ""}`} role="img" aria-label={`${name}: ${creditsText(remaining)} left`}>
          <span style={{ width: `${pct}%` }} />
        </div>
        <span className="num jp-pct">{Math.round(pct)}%</span>
      </div>
    </section>
  );
}

const STAR = "m12 3 2.7 5.6 6.1.8-4.5 4.2 1.1 6.1L12 16.8l-5.4 2.9 1.1-6.1L3.2 9.4l6.1-.8z";
const STACK = "M5 7c0-1.7 3.1-3 7-3s7 1.3 7 3-3.1 3-7 3-7-1.3-7-3Zm0 0v5c0 1.7 3.1 3 7 3s7-1.3 7-3V7m-14 5v5c0 1.7 3.1 3 7 3s7-1.3 7-3v-5";
const COINS = "M9 14a5 5 0 1 0 0-10 5 5 0 0 0 0 10Zm6.5-7.6A5 5 0 1 1 9.4 16";
const SPARKLE = "M12 3v4M12 17v4M3 12h4M17 12h4M6 6l2.5 2.5M15.5 15.5 18 18M6 18l2.5-2.5M15.5 8.5 18 6";

/** The rarity's icon in a tinted circle: coins, a stack, a star, then a crown. */
export function RarityBadge({ tone }: { tone: Tone | null }) {
  const color = tone?.color ?? "var(--brand)";
  const rank = tone?.rank ?? 0;
  return (
    <span className="jp-rbadge" style={tint(color)} aria-hidden="true">
      {rank >= 3 ? <CrownIcon /> : <Icon d={[COINS, STACK, STAR][rank] ?? SPARKLE} />}
    </span>
  );
}
