"use client";

// The reveal of the Draws page and the free jackpot: the card back shakes, the card flips with an overshoot,
// then particles burst and the card flashes, more for rarer cards. Legendary adds a gold flash at the screen
// edges and a coin shower. Reduced motion shows the card with a fade (app/styles/rarity-card.css).
import { useEffect, useState, type CSSProperties, type ReactNode } from "react";

const BURST: Record<string, number> = { common: 8, uncommon: 10, rare: 12, epic: 16, legendary: 22 };

function Burst({ fx }: { fx: string }) {
  const n = BURST[fx] ?? 8;
  return (
    <div className={`rv-burst fx-${fx}`} aria-hidden="true">
      <i className="rv-flash" />
      {Array.from({ length: n }, (_, i) => (
        <i key={i} className="rv-bit" style={{ "--a": `${(360 / n) * i + (i % 2) * 9}deg`, "--r": `${120 + (i % 3) * 38}px`, "--d": `${(i % 4) * 40}ms` } as CSSProperties} />
      ))}
    </div>
  );
}

/** The legendary extras: a gold flash at the screen edges and coins falling across it. */
function Shower() {
  return (
    <div className="rv-shower" aria-hidden="true">
      <i className="rv-edge" />
      {Array.from({ length: 18 }, (_, i) => (
        <i key={i} className="rv-coin" style={{ "--x": `${(i * 37) % 100}vw`, "--d": `${(i % 6) * 0.16}s`, "--t": `${1.6 + (i % 4) * 0.25}s`, "--s": `${0.7 + (i % 3) * 0.25}` } as CSSProperties} />
      ))}
    </div>
  );
}

/** A card face down, flipped after `delay` ms. `children` can read whether it is up, to start a count-up. */
export function FlipCard({ delay, fx = "common", children }: { delay: number; fx?: string; children: ReactNode | ((up: boolean) => ReactNode) }) {
  const [up, setUp] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setUp(true), delay);
    return () => clearTimeout(t);
  }, [delay]);
  return (
    <div className={`flip fx-${fx}${up ? " is-up" : ""}`}>
      <div className="flip-in">
        <div className="gback" aria-hidden="true"><span className="mark" /></div>
        <div className="gfront">{typeof children === "function" ? children(up) : children}</div>
      </div>
      {up && <Burst fx={fx} />}
      {up && fx === "legendary" && <Shower />}
    </div>
  );
}
