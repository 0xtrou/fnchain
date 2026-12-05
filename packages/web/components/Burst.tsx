import type { CSSProperties } from "react";
import { particles } from "@/lib/fx";

/** A short confetti burst from the centre of the nearest positioned parent. CSS only; hidden under reduced motion. */
export function Burst({ color, count, seed }: { color: string; count: number; seed: number }) {
  const list = particles(count, seed);
  const tones = [color, "var(--brand)", "var(--ink)"];
  return (
    <div className="burst" aria-hidden="true" style={{ "--bc": color } as CSSProperties}>
      <i className="burst-ring" />
      {list.map((p, i) => (
        <i
          key={i}
          className={p.round ? "bp round" : "bp"}
          style={{ "--dx": `${p.dx}px`, "--dy": `${p.dy}px`, "--rot": `${p.rot}deg`, "--s": `${p.size}px`, "--d": `${p.delay}ms`, background: tones[p.tone] } as CSSProperties}
        />
      ))}
    </div>
  );
}
