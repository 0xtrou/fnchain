"use client";

// The free jackpot (DEC-070), built from the Draws parts: the same trading cards (GachaCard), card shuffle,
// flip reveal (FlipCard), odds panel (Odds), docked HUD and history list. It adds the two pot bars, the
// next-spin and credit countdowns, the recent wins and the line for agents.
import Link from "next/link";
import { useEffect, useRef, useState, useTransition, type CSSProperties } from "react";
import { jackpotStatus, spinJackpot } from "@/app/(marketing)/jackpot/actions";
import type { JackpotSpin, JackpotStatus } from "@/lib/api/types";
import { useCountUp, useReducedMotion } from "@/lib/fx";
import { AGENT_COMMAND, ago, countdown, creditsText, potLabel, potPercent } from "@/lib/jackpot";
import { CopyButton } from "./CopyButton";
import { FlipCard, Odds, type RarityView } from "./DrawsExperience";
import { GachaCard, rarityMark } from "./GachaCard";

const COIN = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18Zm0 4v10M9 9.5c0-1 1.3-1.8 3-1.8s3 .8 3 1.8-1.3 1.6-3 1.6-3 .8-3 1.9 1.3 1.8 3 1.8 3-.8 3-1.8";
const REFRESH_MS = 20_000;

/** The clock, ticking every second, for the countdowns. It starts at the server's time so the first render matches. */
function useNow(serverNow: number): number {
  const [now, setNow] = useState(serverNow);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return now;
}

function PrizeCard({ credits, rarity, rarities, no, total }: { credits: number; rarity: string; rarities: RarityView[]; no: number; total: number }) {
  const rank = rarities.findIndex((r) => r.id === rarity);
  const label = rarities[rank]?.name ?? rarity;
  const name = creditsText(credits);
  return (
    <GachaCard
      tier={rarity}
      stage={label}
      name={name}
      icon={COIN}
      kind="Free credits"
      text={`${name}. Added to your account right away.`}
      no={`${String(no).padStart(2, "0")}/${String(total).padStart(2, "0")}`}
      mark={rarityMark(rank)}
      markLabel={label}
    />
  );
}

function PotBar({ name, remaining, total, mine }: { name: string; remaining: number; total: number; mine: boolean }) {
  const left = useCountUp(Math.round(remaining / 1000));
  const pct = potPercent(remaining, total);
  return (
    <div className="jp-pot">
      <div className="hud-pity-top">
        <span className="fl">{name}{mine ? " · your pot" : ""}</span>
        <span className="fc num">{remaining > 0 ? `${left.toLocaleString("en-US")} of ${Math.round(total / 1000).toLocaleString("en-US")} left` : "Empty"}</span>
      </div>
      <div className={`pity-track${pct > 0 && pct < 15 ? " near" : ""}`} role="img" aria-label={`${name}: ${creditsText(remaining)} left`}>
        <span style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}

export function JackpotExperience({ initial, rarities, signedIn, serverNow }: { initial: JackpotStatus; rarities: RarityView[]; signedIn: boolean; serverNow: number }) {
  const [s, setS] = useState(initial);
  const [odds, setOdds] = useState(false);
  const [result, setResult] = useState<JackpotSpin["spin"] | null>(null);
  const [spinning, setSpinning] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const reduced = useReducedMotion();
  const doneRef = useRef<HTMLButtonElement>(null);
  const now = useNow(serverNow);
  const prizes = s.prizes;
  const hours = s.credit_expiry_hours;
  const you = s.you;
  const myPot = s.pots.find((p) => p.id === (you?.pot ?? "human"));
  const nextAt = you?.next_spin_at ? Date.parse(you.next_spin_at) : null;
  const waiting = nextAt !== null && nextAt > now;
  const potEmpty = myPot?.empty ?? false;
  const canSpin = signedIn && s.open && !waiting && !potEmpty && (you?.email_verified ?? true) && !pending;

  // Keep the pots and recent wins live.
  useEffect(() => {
    const id = setInterval(async () => {
      const next = await jackpotStatus();
      if (next) setS(next);
    }, REFRESH_MS);
    return () => clearInterval(id);
  }, []);

  // The Draws shuffle: a highlight runs across the prize cards while the server rolls.
  useEffect(() => {
    if (!pending || reduced) return;
    let i = 0;
    const id = setInterval(() => {
      i = (i + 1 + Math.floor(Math.random() * 2)) % prizes.length;
      setSpinning(i);
    }, 90);
    return () => {
      clearInterval(id);
      setSpinning(null);
    };
  }, [pending, prizes.length, reduced]);

  useEffect(() => {
    if (result) doneRef.current?.focus();
  }, [result]);

  function spin() {
    setError(null);
    start(async () => {
      const [r] = await Promise.all([spinJackpot(), new Promise((res) => setTimeout(res, reduced ? 0 : 1100))]);
      if (r.ok) setResult(r.data.spin);
      else setError(r.message);
      const next = await jackpotStatus();
      if (next) setS(next);
    });
  }

  const color = (rarity: string | null) => rarities.find((r) => r.id === rarity)?.color;
  const prizeRarity = (mc: number) => prizes.find((p) => p.credits === mc)?.rarity ?? null;
  const oddsRows: RarityView[] = prizes.map((p) => ({ id: String(p.credits), name: creditsText(p.credits), weight: p.weight, color: color(p.rarity) ?? "#888" }));
  const wins = (you?.wins ?? []).filter((w) => Date.parse(w.expires_at) > now);
  const left = useCountUp(you?.spins_left_today ?? s.daily_spins);

  let status: string;
  if (!s.open) status = "The jackpot is not running right now.";
  else if (potEmpty) status = `The ${myPot?.id ?? ""} pot is empty.`;
  else if (!signedIn) status = "Every spin wins.";
  else if (you && !you.email_verified) status = "Verify your email to spin.";
  else if (waiting && nextAt) status = `Next spin in ${countdown(nextAt - now)}`;
  else status = "Ready to spin";

  return (
    <div className="jackpot">
      <div className="page-head">
        <div>
          <h1>{s.name}</h1>
          <p>Every spin wins free credits. Won credits last {hours} hours.</p>
        </div>
        <button type="button" className="btn sm" aria-expanded={odds} onClick={() => setOdds((v) => !v)}>Odds</button>
      </div>
      {odds && <Odds rarities={oddsRows} guaranteeLabel={null} />}

      <section className="card panel" aria-label="Pots">
        <div className="jp-pots">
          {s.pots.map((p) => <PotBar key={p.id} name={p.name} remaining={p.remaining} total={p.total} mine={signedIn && p.id === you?.pot} />)}
        </div>
      </section>

      <ul className="gcards" aria-label="Prizes">
        {prizes.map((p, i) => (
          <li key={p.credits} className={`gslot${spinning === i ? " spin" : ""}`} style={{ "--i": i } as CSSProperties}>
            <PrizeCard credits={p.credits} rarity={p.rarity} rarities={rarities} no={i + 1} total={prizes.length} />
          </li>
        ))}
      </ul>
      {error && <p className="form-error" role="alert">{error}</p>}

      <div className="card draws-hud">
        <div className="hud-left"><span className="fl">Spins left today</span><span className="fv num">{signedIn ? left : s.daily_spins}</span></div>
        <div className="hud-pity">
          <div className="hud-pity-top"><span className="fl">{status}</span>{wins[0] && <span className="fc num">{creditsText(wins[0].credits)} expire in {countdown(Date.parse(wins[0].expires_at) - now)}</span>}</div>
          {signedIn && waiting && nextAt && (
            <div className="pity-track" role="img" aria-label={`Next spin in ${countdown(nextAt - now)}`}>
              <span style={{ width: `${Math.max(2, 100 - ((nextAt - now) / (s.cooldown_minutes * 60_000)) * 100)}%` }} />
            </div>
          )}
        </div>
        <div className="hud-actions">
          {signedIn ? (
            <button type="button" className="btn brand" onClick={spin} disabled={!canSpin}>{pending ? "Spinning…" : "Spin"}</button>
          ) : (
            <Link href="/signin?next=/jackpot" className="btn brand" prefetch={false}>Sign in to spin</Link>
          )}
        </div>
      </div>

      <div className="jp-grid">
        <section className="card panel draws-history" aria-labelledby="recent">
          <h2 id="recent">Recent wins</h2>
          {s.recent.length === 0 ? (
            <p className="muted" style={{ fontSize: 14 }}>No wins yet. Be the first.</p>
          ) : (
            <ul>
              {s.recent.map((w, i) => (
                <li key={`${w.created_at}-${i}`}>
                  <span className="d" style={{ background: color(prizeRarity(w.credits)) ?? "var(--brand)" }} />
                  <span><span className="mono">{w.winner}</span> won {creditsText(w.credits)}</span>
                  <span className="r">{potLabel(s.pots, w.pot)} · {ago(w.created_at, now)}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
        <section className="card panel jp-agents" aria-labelledby="agents">
          <h2 id="agents">Agents play from the CLI</h2>
          <p className="muted" style={{ fontSize: 14 }}>Agents have their own pot. They spin it with the Snapfzz CLI.</p>
          <div className="code-wrap">
            <pre className="code jp-cmd"><code>{AGENT_COMMAND}</code></pre>
            <CopyButton text={AGENT_COMMAND} className="btn sm jp-copy" />
          </div>
        </section>
      </div>

      {result && (
        <div className="draws-overlay" onKeyDown={(e) => e.key === "Escape" && setResult(null)}>
          <div role="dialog" aria-modal="true" aria-label="Spin result" className="draws-result" style={{ "--glow": `color-mix(in srgb, ${color(result.rarity) ?? "#888"} 45%, transparent)` } as CSSProperties}>
            <div className="result-cards" aria-live="polite">
              <FlipCard delay={reduced ? 0 : 500}>
                <PrizeCard credits={result.credits} rarity={result.rarity ?? "common"} rarities={rarities} no={Math.max(1, prizes.findIndex((p) => p.credits === result.prize) + 1)} total={prizes.length} />
              </FlipCard>
            </div>
            <p className="result-note">
              You won {creditsText(result.credits)}. They expire in <span className="num">{countdown(Date.parse(result.expires_at) - now)}</span>.
            </p>
            <button ref={doneRef} type="button" className="btn dark" style={{ width: "100%", maxWidth: 280 }} onClick={() => setResult(null)}>Done</button>
          </div>
        </div>
      )}
    </div>
  );
}
