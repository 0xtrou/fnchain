"use client";

// The free jackpot (DEC-070): a fan of prize cards between the two pots, the Spin button, the prize ladder,
// recent wins and the line for agents. Prizes, rarities and colours come from the config the service sends
// (GET /v1/jackpot) and the Draws rarity config; the reveal is the Draws flip (Reveal.tsx).
import Link from "next/link";
import { useEffect, useRef, useState, useTransition, type CSSProperties } from "react";
import { jackpotStatus, spinJackpot } from "@/app/(marketing)/jackpot/actions";
import { track } from "@/lib/analytics/client";
import type { JackpotPrize, JackpotSpin, JackpotStatus } from "@/lib/api/types";
import { useCountUp, useReducedMotion } from "@/lib/fx";
import { AGENT_COMMAND, ago, countdown, creditsText, fanOrder, noFreeSpins, potLabel } from "@/lib/jackpot";
import { CopyButton } from "./CopyButton";
import { Odds, type RarityView } from "./DrawsExperience";
import { BOLT_ICON, CLOCK_ICON, COPY_ICON, CrownIcon, Icon, PotCard, RarityBadge, SIGNAL_ICON, SPIN_ICON, Spark, TERMINAL_ICON } from "./JackpotParts";
import { RarityCard, fxOf, type Tone } from "./RarityCard";
import { FlipCard } from "./Reveal";

const REFRESH_MS = 20_000;
const wait = (ms: number) => new Promise((res) => setTimeout(res, ms));

/** The clock, ticking every second, for the countdowns. It starts at the server's time so the first render matches. */
function useNow(serverNow: number): number {
  const [now, setNow] = useState(serverNow);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return now;
}

export function JackpotExperience({ initial, rarities, signedIn, serverNow }: { initial: JackpotStatus; rarities: RarityView[]; signedIn: boolean; serverNow: number }) {
  const [s, setS] = useState(initial);
  const [odds, setOdds] = useState(false);
  const [result, setResult] = useState<JackpotSpin["spin"] | null>(null);
  const [settle, setSettle] = useState<number | null>(null);
  const [hot, setHot] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const reduced = useReducedMotion();
  const doneRef = useRef<HTMLButtonElement>(null);
  const now = useNow(serverNow);
  const prizes = s.prizes;
  const fan = fanOrder(prizes);
  const centre = Math.floor(fan.length / 2);
  const topCredits = fan[centre]?.credits;
  const you = s.you;
  const myPot = s.pots.find((p) => p.id === (you?.pot ?? "human"));
  const nextAt = you?.next_spin_at ? Date.parse(you.next_spin_at) : null;
  const waiting = nextAt !== null && nextAt > now;
  const potEmpty = myPot?.empty ?? false;
  const freeGrants = you?.free_grants ?? true;
  const canSpin = signedIn && s.open && !waiting && !potEmpty && (you?.email_verified ?? true) && freeGrants && !pending;
  const shuffling = pending && settle === null && !reduced;

  // Keep the pots and recent wins live.
  useEffect(() => {
    const id = setInterval(async () => {
      const next = await jackpotStatus();
      if (next) setS(next);
    }, REFRESH_MS);
    return () => clearInterval(id);
  }, []);

  // While the server rolls, a highlight jumps across the shuffling cards.
  useEffect(() => {
    if (!shuffling) return;
    let i = 0;
    const id = setInterval(() => {
      i = (i + 1 + Math.floor(Math.random() * 2)) % fan.length;
      setHot(i);
    }, 110);
    return () => {
      clearInterval(id);
      setHot(null);
    };
  }, [shuffling, fan.length]);

  useEffect(() => {
    if (result) doneRef.current?.focus();
  }, [result]);

  function spin() {
    setError(null);
    start(async () => {
      const [r] = await Promise.all([spinJackpot(), wait(reduced ? 0 : 1400)]);
      if (r.ok) {
        track("jackpot_spin", { prize_tier: prizeRarity(r.data.spin.prize) ?? "unknown" });
        // The fan slows down and the won card rises to the centre, then it flips in the result.
        setSettle(Math.max(0, fan.findIndex((p) => p.credits === r.data.spin.prize)));
        await wait(reduced ? 0 : 1000);
        setResult(r.data.spin);
        setSettle(null);
      } else setError(r.message);
      const next = await jackpotStatus();
      if (next) setS(next);
    });
  }

  const byId = Object.fromEntries(rarities.map((r, i) => [r.id, { r, i }]));
  const toneOf = (rarity: string | null): Tone | null => {
    const hit = rarity ? byId[rarity] : undefined;
    return hit ? { id: hit.r.id, name: hit.r.name, color: hit.r.color, rank: hit.i } : null;
  };
  const fallback: Tone = { id: "common", name: "Prize", color: "#888", rank: 0 };
  const toneFor = (p: JackpotPrize): Tone => toneOf(p.rarity) ?? fallback;
  const prizeRarity = (mc: number) => prizes.find((p) => p.credits === mc)?.rarity ?? null;
  const oddsRows: RarityView[] = prizes.map((p) => ({ id: String(p.credits), name: creditsText(p.credits), weight: p.weight, color: toneFor(p).color }));
  const wins = (you?.wins ?? []).filter((w) => Date.parse(w.expires_at) > now);
  const left = useCountUp(you?.spins_left_today ?? s.daily_spins);
  const ladder = [...prizes].sort((a, b) => a.credits - b.credits);
  const resultTone = result ? toneOf(result.rarity) ?? fallback : null;

  let status: string | null = null;
  if (!s.open) status = "The jackpot is not running right now.";
  else if (potEmpty) status = `The ${myPot?.id ?? ""} pot is empty.`;
  else if (signedIn && you && !you.email_verified) status = "Verify your email to spin.";
  else if (signedIn && you && !freeGrants) status = noFreeSpins(you.free_grants_block);

  const [cmdHead, ...cmdRest] = AGENT_COMMAND.split(" && ");

  return (
    <div className={result ? "jackpot has-result" : "jackpot"}>
      <section className="jp-hero" aria-label="Spin">
        <header className="jp-title">
          <h1>{s.name}<Spark /></h1>
          <p>Every spin wins free credits. Won credits last {s.credit_expiry_hours} hours.</p>
        </header>

        {s.pots.map((p) => (
          <div key={p.id} className={`jp-side jp-side-${p.id === "agent" ? "right" : "left"}`}>
            <PotCard id={p.id} name={p.name} remaining={p.remaining} total={p.total} mine={signedIn && p.id === you?.pot} />
          </div>
        ))}

        <ul className={`jp-fan${shuffling ? " shuffle" : ""}${settle !== null ? " settle" : ""}`} aria-label="Prizes">
          {fan.map((p, i) => {
            const o = i - centre;
            const cls = `jp-slot${i === centre ? " centre" : ""}${hot === i ? " hot" : ""}${settle === i ? " rise" : ""}`;
            return (
              <li key={p.credits} className={cls} style={{ "--o": o, "--a": Math.abs(o), "--k": i, zIndex: settle === i ? 20 : 10 - Math.abs(o) } as CSSProperties}>
                <div className="jp-move">
                  <RarityCard tone={toneFor(p)} ranks={rarities.length} credits={p.credits} top={p.credits === topCredits} />
                </div>
              </li>
            );
          })}
        </ul>

        <div className="jp-spin">
          {signedIn ? (
            <button type="button" className="jp-spin-btn" onClick={spin} disabled={!canSpin}>
              {waiting && nextAt && !pending ? (
                <><Icon d={CLOCK_ICON} />Next spin in <span className="num">{countdown(nextAt - now)}</span></>
              ) : (
                <><Icon d={SPIN_ICON} className={pending ? "turning" : undefined} />{pending ? "Spinning…" : "Spin"}</>
              )}
            </button>
          ) : (
            <Link href="/signin?next=/jackpot" className="jp-spin-btn" prefetch={false}><Icon d={SPIN_ICON} />Sign in to spin</Link>
          )}
          <p className="jp-left">Spins left today: <span className="jp-count num">{signedIn ? left : s.daily_spins}</span></p>
          {status && <p className="jp-status">{status}</p>}
          {wins[0] && !result && <p className="jp-status num">{creditsText(wins[0].credits)} expire in {countdown(Date.parse(wins[0].expires_at) - now)}</p>}
          {error && <p className="form-error" role="alert">{error}</p>}
        </div>
      </section>

      <section className="jp-ladder" aria-labelledby="ladder">
        <div className="jp-ladder-head">
          <h2 id="ladder">Prize ladder</h2>
          <p>You can win one of these credit rewards on every spin.</p>
          <button type="button" className="jp-link" aria-expanded={odds} onClick={() => setOdds((v) => !v)}>{odds ? "Hide odds" : "See odds"}</button>
        </div>
        <ul>
          {ladder.map((p) => {
            const t = toneFor(p);
            return (
              <li key={p.credits} className={`jp-chip fx-${fxOf(t, rarities.length)}`} style={{ "--c": t.color } as CSSProperties}>
                <span className="jp-chip-name">{fxOf(t, rarities.length) === "legendary" ? <CrownIcon /> : <i className="jp-dot" />}{t.name}</span>
                <b className="num">{creditsText(p.credits)}</b>
              </li>
            );
          })}
        </ul>
      </section>
      {odds && <Odds rarities={oddsRows} guaranteeLabel={null} />}

      <section className="jp-wins" aria-labelledby="recent">
        <div className="jp-wins-head">
          <Icon d={BOLT_ICON} className="jp-bolt" />
          <h2 id="recent">Recent wins</h2>
          <span className="jp-live">Live</span>
          <span className="jp-rt"><Icon d={SIGNAL_ICON} />Updates in real time</span>
        </div>
        {s.recent.length === 0 ? (
          <p className="jp-empty">No wins yet. Be the first.</p>
        ) : (
          <ul tabIndex={0} aria-label="Recent wins">
            {s.recent.map((w, i) => (
              <li key={`${w.created_at}-${i}`}>
                <RarityBadge tone={toneOf(prizeRarity(w.credits))} />
                <span className="jp-win-text"><span className="mono">{w.winner} won</span><b className="num">{creditsText(w.credits)}</b></span>
                <span className="jp-win-meta"><span>{ago(w.created_at, now)}</span><span>{potLabel(s.pots, w.pot)}</span></span>
              </li>
            ))}
          </ul>
        )}
      </section>

      <section className="jp-cli" aria-labelledby="agents">
        <span className="jp-cli-icon"><Icon d={TERMINAL_ICON} /></span>
        <div className="jp-cli-text">
          <h2 id="agents">Agents play from the CLI</h2>
          <p>Automate spins for your agents and integrate rewards into your workflows.</p>
        </div>
        <div className="jp-cmd">
          <code>{cmdHead}{cmdRest.map((c) => <span key={c}> <span className="amp">&amp;&amp;</span> {c}</span>)}</code>
          <CopyButton text={AGENT_COMMAND} className="jp-copy" ariaLabel="Copy command" label={<Icon d={COPY_ICON} />} />
        </div>
      </section>

      <p className="jp-sr" aria-live="polite">{result ? `You won ${creditsText(result.credits)}. They expire in ${s.credit_expiry_hours} hours.` : ""}</p>

      {result && resultTone && (
        <div className="draws-overlay" onKeyDown={(e) => e.key === "Escape" && setResult(null)}>
          <div role="dialog" aria-modal="true" aria-label="Spin result" className="draws-result" style={{ "--glow": `color-mix(in srgb, ${resultTone.color} 32%, transparent)` } as CSSProperties}>
            <div className="result-cards">
              <FlipCard delay={reduced ? 0 : 650} fx={fxOf(resultTone, rarities.length)}>
                {(up) => <RarityCard tone={resultTone} ranks={rarities.length} credits={up ? result.credits : 0} count top={result.prize === topCredits} label={`${resultTone.name}: ${creditsText(result.credits)}`} />}
              </FlipCard>
            </div>
            <p className="result-note">
              You won {creditsText(result.credits)}. They expire in <span className="num">{countdown(Date.parse(result.expires_at) - now)}</span>.
            </p>
            <button ref={doneRef} type="button" className="btn brand" style={{ width: "100%", maxWidth: 280 }} onClick={() => setResult(null)}>Done</button>
          </div>
        </div>
      )}
    </div>
  );
}
