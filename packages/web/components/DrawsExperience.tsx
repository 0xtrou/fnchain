"use client";

import Link from "next/link";
import { useEffect, useRef, useState, useTransition } from "react";
import { pullDraws } from "@/app/app/actions";
import type { DrawState, Pull } from "@/lib/api/types";

export type TileView = { id: string; name: string; rarity: string; rarityLabel: string; span: number; icon: string };
export type RarityView = { id: string; name: string; weight: number; color: string; from: string; to: string; glow: string };

type CardProps = { name: string; rarity: string; rarityLabel: string; icon: string; r: RarityView; stars: number; big?: boolean };

function GameCard({ name, rarityLabel, icon, r, stars, big, rarity }: CardProps) {
  return (
    <div className={`gcard r-${rarity}${big ? " big" : ""}`} style={{ "--c1": r.from, "--c2": r.to, "--glow": r.glow } as React.CSSProperties}>
      <div className="gframe">
        <div className="gtop">
          <span className="grar">{rarityLabel}</span>
          <span className="gstars" aria-hidden="true">{"★".repeat(stars)}</span>
        </div>
        <div className="gart">
          <svg viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d={icon} />
          </svg>
        </div>
        <div className="gname">{name}</div>
      </div>
      <i className="gshine" aria-hidden="true" />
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
    <div className={up ? "flip up" : "flip"}>
      <div className="flip-in">
        <div className="gback" aria-hidden="true"><span className="mark" style={{ width: 56, height: 56, borderRadius: 14 }} /></div>
        <div className="gfront">{children}</div>
      </div>
    </div>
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
  history: (Pull & { rarityLabel: string; rewardName: string })[];
  maxBatch: number;
}) {
  const [state, setState] = useState(initial);
  const [odds, setOdds] = useState(false);
  const [results, setResults] = useState<(Pull & { rarityLabel: string; rewardName: string })[] | null>(null);
  const [spinning, setSpinning] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const doneRef = useRef<HTMLButtonElement>(null);
  const starsOf = (id: string) => Math.max(1, rarities.findIndex((x) => x.id === id) + 1);
  const byId = Object.fromEntries(rarities.map((r) => [r.id, r]));
  const label = Object.fromEntries(tiles.map((t) => [t.id, t.name]));
  const rarityLabel = Object.fromEntries(rarities.map((r) => [r.id, r.name]));

  // Shuffle a highlight across the tiles while the server decides.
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

  useEffect(() => {
    if (results) doneRef.current?.focus();
  }, [results]);

  function draw(count: number) {
    setError(null);
    start(async () => {
      const [r] = await Promise.all([pullDraws(count), new Promise((res) => setTimeout(res, 900))]);
      if (r.ok) {
        setState(r.data.draws);
        setResults(r.data.pulls.map((p) => ({ ...p, rarityLabel: rarityLabel[p.rarity] ?? p.rarity, rewardName: label[p.reward.id] ?? p.reward.name })));
      } else setError(r.message);
    });
  }

  const best = results ? [...results].sort((a, b) => rarities.findIndex((x) => x.id === b.rarity) - rarities.findIndex((x) => x.id === a.rarity))[0] : null;
  const bestR = best ? byId[best.rarity] : null;
  const toLegendary = Math.max(0, state.legendary_hard_pity - state.pity);
  const batch = Math.min(maxBatch, state.pulls_available);

  return (
    <div className="draws-page" data-theme="dark">
      <div className="wrap draws-top">
        <Link href="/app/billing" className="draws-back">‹ Billing</Link>
        <span style={{ flex: 1 }} />
        <button type="button" className="draws-odds-btn" aria-expanded={odds} onClick={() => setOdds((v) => !v)}>Odds</button>
      </div>

      <div className="wrap draws-body">
        <div className="draws-board">
          <div className="draws-title">
              <span className="mark" aria-hidden="true" style={{ width: 32, height: 32, borderRadius: 9 }} />
              <h1 className="dh">Monthly<br /><span>draws</span></h1>
              <span className="draws-sub">Extra credits, free jobs and perk trials. Rewards apply to your account right away.</span>
          </div>
          <div className="draws-cards">
            {tiles.map((t) => {
              const r = byId[t.rarity]!;
              return (
                <div key={t.id} className={`gslot${spinning === t.id ? " spin" : ""}`}>
                  <GameCard name={t.name} rarity={t.rarity} rarityLabel={t.rarityLabel} icon={t.icon} r={r} stars={starsOf(t.rarity)} />
                </div>
              );
            })}
          </div>
        </div>
        {odds && (
          <div className="draws-odds" role="region" aria-label="Odds">
            {rarities.map((r) => (
              <span key={r.id}><span className="d" style={{ background: r.color }} />{r.name} {r.weight}%</span>
            ))}
            {guaranteeLabel && <span style={{ color: "#A3A3A3" }}>Your plan: {guaranteeLabel} each month</span>}
          </div>
        )}
        {error && <p className="draws-error" role="alert">{error}</p>}

        {history.length > 0 && (
          <section className="draws-history" aria-labelledby="hist">
            <h2 id="hist">History</h2>
            <ul>
              {history.slice(0, 12).map((p) => (
                <li key={p.id}>
                  <span className="d" style={{ background: byId[p.rarity]?.color }} />
                  <span>{p.rewardName}</span>
                  <span className="r">{p.rarityLabel}{p.guaranteed ? " · guaranteed" : ""}</span>
                </li>
              ))}
            </ul>
          </section>
        )}
      </div>

      <div className="draws-barwrap">
        <div className="draws-bar">
          <span className="left"><b className="num">{state.pulls_available}</b>draws left</span>
          <Link href="/pricing" className="db ghost">+ Get more draws</Link>
          <span className="pity">Legendary within {toLegendary}</span>
          <button type="button" className="db go" onClick={() => draw(1)} disabled={pending || state.pulls_available < 1}>{pending ? "Drawing…" : "Draw ×1"}</button>
          {maxBatch > 1 && (
            <button type="button" className="db alt" onClick={() => draw(batch)} disabled={pending || state.pulls_available < 2}>Draw ×{Math.max(2, batch)}</button>
          )}
        </div>
      </div>

      {results && best && bestR && (
        <div className="draws-overlay" onKeyDown={(e) => e.key === "Escape" && setResults(null)}>
          <div role="dialog" aria-modal="true" aria-label="Draw result" className="draws-result" style={{ "--glow": bestR.glow, "--c1": bestR.from } as React.CSSProperties}>
            <div className={results.length > 1 ? "result-cards many" : "result-cards"} aria-live="polite">
              {results.map((p, i) => {
                const r = byId[p.rarity]!;
                const t = tiles.find((x) => x.id === p.reward.id);
                return (
                  <FlipCard key={p.id} delay={500 + i * 280}>
                    <GameCard name={p.rewardName} rarity={p.rarity} rarityLabel={p.rarityLabel} icon={t?.icon ?? "M12 5v14M5 12h14"} r={r} stars={starsOf(p.rarity)} big={results.length === 1} />
                  </FlipCard>
                );
              })}
            </div>
            <p className="result-note">
              {results.length === 1 ? `${best.rarityLabel}: ${best.rewardName}` : `Best: ${best.rarityLabel}, ${best.rewardName}`}. Added to your account.
            </p>
            <button ref={doneRef} type="button" className="db go" style={{ width: "100%", maxWidth: 320 }} onClick={() => setResults(null)}>Done</button>
          </div>
        </div>
      )}
    </div>
  );
}
