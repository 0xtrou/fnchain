"use client";

// The rarity card of the Draws page and the free jackpot: a glossy frame in the rarity's colour, a light panel
// with sunburst rays, a ribbon, coin stacks and a white amount panel. Each rarity has its own idle motion
// (app/styles/rarity-card.css); it pauses offscreen and in a hidden tab, and is off under reduced motion.
import { useEffect, useRef, type CSSProperties, type ReactNode } from "react";
import { formatCredits } from "@/lib/credits";
import { pointerLeave, pointerMove, useCountUp } from "@/lib/fx";
import { fxOf, type Tone } from "@/lib/rarity-fx";

export { fxOf, type Tone };

const BOLT = "M61 57.5 52 70h6l-2.5 11L65 67.5h-6.2z";

function Coin({ x, y }: { x: number; y: number }) {
  return (
    <g>
      <path className="cn-side" d={`M${x - 17} ${y}v5.5a17 6.5 0 0 0 34 0v-5.5z`} />
      <ellipse className="cn-top" cx={x} cy={y} rx="17" ry="6.5" />
      <ellipse className="cn-ring" cx={x} cy={y} rx="10.5" ry="3.8" />
      <path className="cn-mini" d={`M${x + 1.5} ${y - 3}l-4 3.6h3l-1.2 2.6 4-3.6h-3z`} />
    </g>
  );
}

/** Coin stacks in the rarity colour, rarer ones taller. The front coin shows a bolt, or `icon` (a 24px path). */
export function CoinStack({ rank, icon }: { rank: number; icon?: string }) {
  const back = 2 + Math.min(rank, 3);
  const right = 1 + Math.min(rank, 3);
  return (
    <svg className="rc-coins" viewBox="0 0 120 96" aria-hidden="true">
      <g className="rc-stacks">
        {Array.from({ length: back }, (_, i) => <Coin key={`b${i}`} x={40} y={60 - i * 6} />)}
        {Array.from({ length: right }, (_, i) => <Coin key={`r${i}`} x={82} y={66 - i * 6} />)}
      </g>
      <g className="rc-front">
        <circle className="cn-edge" cx="60" cy="70" r="19" />
        <circle className="cn-face" cx="58.5" cy="68.5" r="17" />
        <circle className="cn-ring" cx="58.5" cy="68.5" r="12" />
        {icon ? (
          <path className="cn-icon" d={icon} transform="translate(49 59) scale(0.8)" />
        ) : (
          <path className="cn-bolt" d={BOLT} />
        )}
      </g>
    </svg>
  );
}

const SPARK = "M12 2c.6 4.6 2.4 6.4 7 7-4.6.6-6.4 2.4-7 7-.6-4.6-2.4-6.4-7-7 4.6-.6 6.4-2.4 7-7Z";
const STAR = "m12 3 2.7 5.6 6.1.8-4.5 4.2 1.1 6.1L12 16.8l-5.4 2.9 1.1-6.1L3.2 9.4l6.1-.8z";
const CROWN = "M3 8l4.5 4L12 5l4.5 7L21 8l-2 11H5z";

/** The ribbon's icon: none for the two commonest families, then a spark, a star and a crown. */
function RibbonIcon({ fx }: { fx: string }) {
  const d = fx === "rare" ? SPARK : fx === "epic" ? STAR : fx === "legendary" ? CROWN : null;
  return d ? <svg viewBox="0 0 24 24" aria-hidden="true"><path d={d} fill="currentColor" /></svg> : null;
}

// Particle spots, as % of the art window, with a delay in seconds.
const SPARKS: [number, number, number][] = [[14, 18, 0], [84, 14, 0.7], [90, 62, 1.4], [8, 66, 2.1], [50, 6, 1.1], [30, 40, 1.8]];
const EMBERS: [number, number, number][] = [[18, 92, 0], [34, 96, 0.9], [52, 94, 1.7], [68, 96, 0.4], [82, 92, 1.3], [44, 98, 2.2]];
const counts: Record<string, [number, number]> = { rare: [3, 0], epic: [4, 6], legendary: [6, 4] };

function Particles({ fx }: { fx: string }) {
  const [sparks, embers] = counts[fx] ?? [0, 0];
  const at = ([x, y, d]: [number, number, number]) => ({ "--x": `${x}%`, "--y": `${y}%`, "--d": `${d}s` }) as CSSProperties;
  return (
    <>
      {SPARKS.slice(0, sparks).map((p, i) => (
        <svg key={`s${i}`} className="rc-spark" style={at(p)} viewBox="0 0 24 24" aria-hidden="true"><path d={SPARK} /></svg>
      ))}
      {EMBERS.slice(0, embers).map((p, i) => <i key={`e${i}`} className="rc-ember" style={at(p)} aria-hidden="true" />)}
    </>
  );
}

function Laurel({ flip }: { flip?: boolean }) {
  return (
    <svg className={`rc-laurel${flip ? " mirror" : ""}`} viewBox="0 0 16 32" aria-hidden="true">
      <path d="M12 30C5 25 3 16 6 4" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
      {[8, 14, 20, 25].map((y, i) => <ellipse key={y} cx={i % 2 ? 9.5 : 3.8} cy={y} rx="3.2" ry="1.6" transform={`rotate(${i % 2 ? -40 : 40} ${i % 2 ? 9.5 : 3.8} ${y})`} fill="currentColor" />)}
    </svg>
  );
}

function Counted({ mc }: { mc: number }) {
  // Whole credits while it counts, so the number does not flicker with decimals.
  const v = useCountUp(Math.round(mc / 1000), 900);
  return <>{formatCredits(v === Math.round(mc / 1000) ? mc : v * 1000)}</>;
}

/** Pause the idle loops while the card is offscreen or the tab is hidden: `data-idle="off"` on the card. */
function useIdlePause(ref: React.RefObject<HTMLDivElement | null>) {
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    let onscreen = true;
    const set = () => {
      el.dataset.idle = onscreen && document.visibilityState === "visible" ? "on" : "off";
    };
    const io = new IntersectionObserver(([e]) => {
      onscreen = e?.isIntersecting ?? true;
      set();
    });
    io.observe(el);
    document.addEventListener("visibilitychange", set);
    return () => {
      io.disconnect();
      document.removeEventListener("visibilitychange", set);
    };
  }, [ref]);
}

export type RarityCardProps = {
  tone: Tone;
  /** Number of ranks in the config, to pick the motion family when ids are not the standard ones. */
  ranks?: number;
  /** Millicredits: shown as the bold amount over "credits". */
  credits?: number;
  /** Text in place of the amount (a Draws reward), with `unit` under it. */
  title?: string;
  unit?: string;
  /** A 24px path for the front coin, in place of the bolt. */
  icon?: string;
  /** The biggest prize: raised, with laurels. */
  top?: boolean;
  /** Count the amount up from zero (the reveal). */
  count?: boolean;
  /** Accessible name for the card. */
  label?: string;
  extra?: ReactNode;
};

export function RarityCard({ tone, ranks, credits, title, unit, icon, top, count, label, extra }: RarityCardProps) {
  const ref = useRef<HTMLDivElement>(null);
  useIdlePause(ref);
  const fx = fxOf(tone, ranks);
  const crown = top || fx === "legendary";
  const amount = credits === undefined ? null : count ? <Counted mc={credits} /> : formatCredits(credits);
  return (
    <div
      ref={ref}
      className={`rc fx-${fx}${top ? " top" : ""}`}
      style={{ "--base": tone.color } as CSSProperties}
      role="img"
      aria-label={label ?? `${tone.name}: ${credits === undefined ? title : `${formatCredits(credits)} credits`}`}
      onPointerMove={(e) => pointerMove(e, 8)}
      onPointerLeave={pointerLeave}
    >
      <div className="rc-float">
        <div className="rc-frame">
          <div className="rc-panel">
            <i className="rc-rays" aria-hidden="true" />
            <span className="rc-ribbon"><RibbonIcon fx={fx} />{tone.name}</span>
            <div className="rc-art">
              <div className="rc-bob"><CoinStack rank={tone.rank} icon={icon} /></div>
              <i className="rc-glint" aria-hidden="true" />
              <Particles fx={fx} />
            </div>
            <div className="rc-amount">
              {crown && <Laurel />}
              <div>
                {amount !== null ? <b className="num">{amount}</b> : <b className="rc-title">{title}</b>}
                <span>{amount !== null ? "credits" : unit}</span>
              </div>
              {crown && <Laurel flip />}
            </div>
          </div>
          <i className="rc-sheen" aria-hidden="true" />
          <i className="rc-glare" aria-hidden="true" />
        </div>
      </div>
      {extra}
    </div>
  );
}
