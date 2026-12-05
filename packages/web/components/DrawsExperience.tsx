"use client";

import Link from "next/link";
import { useEffect, useRef, useState, useTransition, type CSSProperties } from "react";
import { pullDraws } from "@/app/app/actions";
import type { DrawState, Pull } from "@/lib/api/types";
import { pointerLeave, pointerMove, useCountUp } from "@/lib/fx";
import { Burst } from "./Burst";

export type TileView = { id: string; name: string; rarity: string; rarityLabel: string; icon: string; kind: string; no: number; total: number };
export type RarityView = { id: string; name: string; weight: number; color: string };
type Named = Pull & { rarityLabel: string; rewardName: string };

const fallbackIcon = "M12 5v14M5 12h14";

/** Trading card: rarity frame, art window with the reward icon, name and kind. Rarer cards glow, shimmer and catch the light. */
function GameCard({ t, color, name, rarity, rarityLabel }: { t: TileView | undefined; color: string; name: string; rarity: string; rarityLabel: string }) {
  const icon = t?.icon ?? fallbackIcon;
  return (
    <div className={`pcard r-${rarity}`} style={{ "--rc": color } as CSSProperties} onPointerMove={(e) => pointerMove(e, 8)} onPointerLeave={pointerLeave}>
      <div className="pc-in">
        <div className="pc-art">
          <span className="pc-rar"><i aria-hidden="true" />{rarityLabel}</span>
          {t && <span className="pc-no num">{String(t.no).padStart(2, "0")}/{String(t.total).padStart(2, "0")}</span>}
          <span className="pc-ico" aria-hidden="true">
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round"><path d={icon} /></svg>
          </span>
          <i className="pc-spark s1" aria-hidden="true" />
          <i className="pc-spark s2" aria-hidden="true" />
          <i className="pc-spark s3" aria-hidden="true" />
        </div>
        <div className="pc-info">
          <b>{name}</b>
          <span>{t?.kind ?? "Reward"}</span>
        </div>
      </div>
      <i className="pc-shine" aria-hidden="true" />
      <i className="pc-glare" aria-hidden="true" />
    </div>
  );
}

function FlipCard({ delay, children }: { delay: number; children: React.ReactNode }) {
  const [up, setUp] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setUp(true), delay);
    return () => clearTimeout(t);
  }, [delay]);
  return (
    <div className={up ? "flip is-up" : "flip"}>
      <div className="flip-in">
        <div className="gback" aria-hidden="true"><span className="mark" /></div>
        <div className="gfront">{children}</div>
      </div>
    </div>
  );
}

function Odds({ rarities, guaranteeLabel }: { rarities: RarityView[]; guaranteeLabel: string | null }) {
  return (
    <section className="card panel odds" aria-label="Odds">
      <div className="odds-bar" aria-hidden="true">
        {rarities.map((r, i) => <span key={r.id} style={{ flexGrow: r.weight, background: r.color, animationDelay: `${i * 70}ms` }} />)}
      </div>
      <ul className="odds-list">
        {rarities.map((r) => (
          <li key={r.id}><span className="d" style={{ background: r.color }} /><span>{r.name}</span><b className="num">{r.weight}%</b></li>
        ))}
      </ul>
      {guaranteeLabel && <p className="muted" style={{ fontSize: 14 }}>Your plan: {guaranteeLabel} each month</p>}
    </section>
  );
}

export function DrawsExperience({
  tiles,
  rarities,
  initial,
  guaranteeLabel,
  history,
  maxBatch,
}: {
  tiles: TileView[];
  rarities: RarityView[];
  initial: DrawState;
  guaranteeLabel: string | null;
  history: Named[];
  maxBatch: number;
}) {
  const [state, setState] = useState(initial);
  const [odds, setOdds] = useState(false);
  const [results, setResults] = useState<Named[] | null>(null);
  const [revealedFor, setRevealedFor] = useState<Named[] | null>(null);
  const [hist, setHist] = useState<{ p: Named; fresh: boolean }[]>(() => history.map((p) => ({ p, fresh: false })));
  const [spinning, setSpinning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const doneRef = useRef<HTMLButtonElement>(null);
  const byId = Object.fromEntries(rarities.map((r) => [r.id, r]));
  const rank = (id: string) => rarities.findIndex((x) => x.id === id);
  const label = Object.fromEntries(tiles.map((t) => [t.id, t.name]));
  const rarityLabel = Object.fromEntries(rarities.map((r) => [r.id, r.name]));

  // Shuffle a highlight across the cards while the server decides.
  useEffect(() => {
    if (!pending) return;
    let i = 0;
    const id = setInterval(() => {
      i = (i + 1 + Math.floor(Math.random() * 3)) % tiles.length;
      setSpinning(tiles[i]!.id);
    }, 90);
    return () => {
      clearInterval(id);
      setSpinning(null);
    };
  }, [pending, tiles]);

  const best = results ? [...results].sort((a, b) => rank(b.rarity) - rank(a.rarity))[0] : null;
  const bestIdx = results && best ? results.indexOf(best) : 0;
  const bestRank = best ? rank(best.rarity) : 0;

  useEffect(() => {
    if (!results) return;
    doneRef.current?.focus();
    const t = setTimeout(() => setRevealedFor(results), 500 + bestIdx * 280 + 450);
    return () => clearTimeout(t);
  }, [results, bestIdx]);

  function draw(count: number) {
    setError(null);
    start(async () => {
      const [r] = await Promise.all([pullDraws(count), new Promise((res) => setTimeout(res, 900))]);
      if (r.ok) {
        const named = r.data.pulls.map((p) => ({ ...p, rarityLabel: rarityLabel[p.rarity] ?? p.rarity, rewardName: label[p.reward.id] ?? p.reward.name }));
        setState(r.data.draws);
        setResults(named);
        setHist((h) => [...named.slice().reverse().map((p) => ({ p, fresh: true })), ...h.map((x) => ({ ...x, fresh: false }))]);
      } else setError(r.message);
    });
  }

  const bestColor = best ? byId[best.rarity]?.color ?? "var(--brand)" : "var(--brand)";
  const revealed = results !== null && revealedFor === results;
  const toLegendary = Math.max(0, state.legendary_hard_pity - state.pity);
  const pityPct = Math.min(100, (state.pity / Math.max(1, state.legendary_hard_pity)) * 100);
  const batch = Math.min(maxBatch, state.pulls_available);
  const left = useCountUp(state.pulls_available);
  const pity = useCountUp(state.pity);

  return (
    <>
      <div className="page-head">
        <div><h1>Draws</h1><p>Extra credits, free jobs and perk trials. Rewards apply to your account right away.</p></div>
        <button type="button" className="btn sm" aria-expanded={odds} onClick={() => setOdds((v) => !v)}>Odds</button>
      </div>
      {odds && <Odds rarities={rarities} guaranteeLabel={guaranteeLabel} />}

      <div className="draws-cards">
        {tiles.map((t, i) => (
          <div key={t.id} className={`gslot${spinning === t.id ? " spin" : ""}`} style={{ "--i": i } as CSSProperties}>
            <GameCard t={t} color={byId[t.rarity]?.color ?? "#888"} name={t.name} rarity={t.rarity} rarityLabel={t.rarityLabel} />
          </div>
        ))}
      </div>
      {error && <p className="form-error" role="alert">{error}</p>}

      <div className="card draws-hud">
        <div className="hud-left"><span className="fl">Draws left</span><span className="fv num">{left}</span></div>
        <div className="hud-pity">
          <div className="hud-pity-top"><span className="fl">Legendary pity</span><span className="fc num">{pity} of {state.legendary_hard_pity}</span></div>
          <div className={`pity-track${toLegendary <= state.legendary_hard_pity * 0.2 ? " near" : ""}`} role="img" aria-label={`Legendary within ${toLegendary} draws`}>
            <span style={{ width: `${pityPct}%` }} />
          </div>
        </div>
        <div className="hud-actions">
          <Link href="/pricing" className="btn">Get more draws</Link>
          <button type="button" className="btn brand" onClick={() => draw(1)} disabled={pending || state.pulls_available < 1}>{pending ? "Drawing…" : "Draw ×1"}</button>
          {maxBatch > 1 && (
            <button type="button" className="btn dark" onClick={() => draw(batch)} disabled={pending || state.pulls_available < 2}>Draw ×{Math.max(2, batch)}</button>
          )}
        </div>
      </div>

      {hist.length > 0 && (
        <section className="card panel draws-history" aria-labelledby="hist">
          <h2 id="hist">History</h2>
          <ul>
            {hist.slice(0, 12).map(({ p, fresh }) => (
              <li key={p.id} className={fresh ? "fresh" : undefined}>
                <span className="d" style={{ background: byId[p.rarity]?.color }} />
                <span>{p.rewardName}</span>
                <span className="r">{p.rarityLabel}{p.guaranteed ? " · guaranteed" : ""}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {results && best && (
        <div className="draws-overlay" onKeyDown={(e) => e.key === "Escape" && setResults(null)}>
          <div role="dialog" aria-modal="true" aria-label="Draw result" className={`draws-result${revealed ? " revealed" : ""}`} style={{ "--rc": bestColor } as CSSProperties}>
            {revealed && bestRank >= 1 && <Burst color={bestColor} count={[0, 16, 28, 46][Math.min(3, bestRank)]!} seed={results.length * 97 + bestRank} />}
            <div className={results.length > 1 ? "result-cards many" : "result-cards"} aria-live="polite">
              {results.map((p, i) => (
                <FlipCard key={p.id} delay={500 + i * 280}>
                  <GameCard t={tiles.find((x) => x.id === p.reward.id)} color={byId[p.rarity]?.color ?? "#888"} name={p.rewardName} rarity={p.rarity} rarityLabel={p.rarityLabel} />
                </FlipCard>
              ))}
            </div>
            <p className="result-note">
              {results.length === 1 ? `${best.rarityLabel}: ${best.rewardName}` : `Best: ${best.rarityLabel}, ${best.rewardName}`}. Added to your account.
            </p>
            <button ref={doneRef} type="button" className="btn dark" style={{ width: "100%", maxWidth: 280 }} onClick={() => setResults(null)}>Done</button>
          </div>
        </div>
      )}
    </>
  );
}
