"use client";

import Link from "next/link";
import { useEffect, useRef, useState, useTransition } from "react";
import { pullDraws } from "@/app/app/actions";
import type { DrawState, Pull } from "@/lib/api/types";

export type TileView = { id: string; name: string; rarity: string; rarityLabel: string; span: number; icon: string };
export type RarityView = { id: string; name: string; weight: number; color: string; from: string; to: string; glow: string };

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
          <div className="draws-grid m-2col">
            <div className="draws-title m-span">
              <span className="mark" aria-hidden="true" style={{ width: 32, height: 32, borderRadius: 9 }} />
              <h1 className="dh">Monthly<br /><span>draws</span></h1>
              <span className="draws-sub">Extra credits, free jobs and perk trials. Rewards apply to your account right away.</span>
            </div>
            {tiles.map((t) => {
              const r = byId[t.rarity]!;
              return (
                <div
                  key={t.id}
                  className={`tile${spinning === t.id ? " spin" : ""}`}
                  style={{ gridColumn: `span ${t.span}`, background: `linear-gradient(140deg,${r.from},${r.to})`, boxShadow: `0 0 34px ${r.glow}, inset 0 1px 0 rgba(255,255,255,.25)` }}
                >
                  <svg width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" style={{ opacity: 0.9 }}>
                    <path d={t.icon} />
                  </svg>
                  <div className="stack" style={{ gap: 4 }}>
                    <span className="rk">{t.rarityLabel}</span>
                    <b>{t.name}</b>
                  </div>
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
          <div
            role="dialog"
            aria-modal="true"
            aria-label="Draw result"
            className="draws-result"
            style={{ background: `radial-gradient(260px 200px at 50% 20%, ${bestR.glow},#0d1530 70%)`, borderColor: bestR.color, boxShadow: `0 0 80px ${bestR.glow}` }}
          >
            <span className="rk" style={{ color: bestR.from, fontSize: 13 }}>{best.rarityLabel}</span>
            <div className="gem" style={{ background: `linear-gradient(135deg,${bestR.from},${bestR.to})`, boxShadow: `0 0 50px ${bestR.glow}` }}>
              <svg width="56" height="56" viewBox="0 0 24 24" fill="none" stroke="#fff" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
                <path d={tiles.find((t) => t.id === best.reward.id)?.icon ?? "M12 5v14M5 12h14"} />
              </svg>
            </div>
            <b style={{ fontSize: 24, lineHeight: "30px", fontWeight: 700 }}>{best.rewardName}</b>
            {results.length > 1 && (
              <ul className="multi">
                {results.map((p) => (
                  <li key={p.id}><span className="d" style={{ background: byId[p.rarity]?.color }} />{p.rewardName}<span className="r">{p.rarityLabel}</span></li>
                ))}
              </ul>
            )}
            <span style={{ color: "#A3A3A3", fontSize: 14 }}>Added to your account.</span>
            <button ref={doneRef} type="button" className="db go" style={{ width: "100%" }} onClick={() => setResults(null)}>Done</button>
          </div>
        </div>
      )}
    </div>
  );
}
