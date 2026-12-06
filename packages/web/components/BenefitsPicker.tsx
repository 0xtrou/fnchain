"use client";

import { useState, useTransition, type CSSProperties } from "react";
import { saveBenefits } from "@/app/app/actions";
import { useCountUp } from "@/lib/fx";
import { GachaCard, rarityMark } from "./GachaCard";
import { Sheet } from "./Sheet";

export type BenefitView = { id: string; name: string; description: string; minPlan: string; locked: boolean; soon: boolean; trial: string | null };

const icons: Record<string, string> = {
  pnl_unlimited: "M4 19V9M10 19V5M16 19v-8M22 19H2",
  wallet_x2: "M3 7h16a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V7Zm0 0V6a2 2 0 0 1 2-2h12M16 14h2",
  ton_payout_10k: "M22 2 11 13M22 2l-7 20-4-9-9-4 20-7Z",
  zklogin_2k: "M6 11h12v9H6zM8 11V8a4 4 0 0 1 8 0v3",
  tax_report: "M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h5",
  credits_bonus_5: "M5 19 19 5M7 9a2 2 0 1 0 0-4 2 2 0 0 0 0 4Zm10 10a2 2 0 1 0 0-4 2 2 0 0 0 0 4Z",
  rate_x2: "M13 2 4 14h7l-1 8 9-12h-7l1-8Z",
  rollover_3m: "M4 12a8 8 0 0 1 14-5l2 2M20 4v5h-5M20 12a8 8 0 0 1-14 5l-2-2M4 20v-5h5",
  x402_no_markup: "M3 12V3h9l9 9-9 9-9-9ZM7.5 7.5h.01",
  logs_export: "M4 6h16M4 12h16M4 18h10",
  merkle_monthly: "M12 3v6M12 9l-6 6M12 9l6 6M6 15v6M18 15v6",
  priority_queue: "M12 19V5M6 11l6-6 6 6",
  white_label_cards: "M3 6h18v12H3zM3 10h18",
  dedicated_engineer: "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8ZM4 21a8 8 0 0 1 16 0",
  sla_9999: "M12 3 4 6v6c0 5 3.5 8 8 9 4.5-1 8-4 8-9V6l-8-3ZM9 12l2 2 4-4",
};

const iconPath = (id: string) => icons[id] ?? "M12 5v14M5 12h14";
/** Card tier by the plan that unlocks the perk. */
const tiers = ["common", "rare", "epic"];
const planTier = (minPlan: string) => Math.max(0, ["LITE", "PRO", "MAX"].indexOf(minPlan.toUpperCase()));

export function PerkIcon({ id }: { id: string }) {
  return (
    <span className="b-ico" aria-hidden="true">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round"><path d={iconPath(id)} /></svg>
    </span>
  );
}

function Tag({ b }: { b: BenefitView }) {
  if (b.soon) return <span className="badge">Coming soon</span>;
  if (b.locked) return <span className="badge">{b.minPlan} plan</span>;
  return null;
}

export function BenefitsPicker({ items, slots, selected: initial, canChange }: { items: BenefitView[]; slots: number; selected: string[]; canChange: boolean }) {
  const [saved, setSaved] = useState<string[]>(initial);
  const [selected, setSelected] = useState<string[]>(initial);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const dirty = selected.length !== saved.length || selected.some((s) => !saved.includes(s));
  const full = selected.length >= slots;
  const count = useCountUp(saved.length, 500);

  function edit() {
    setSelected(saved);
    setError(null);
    setOpen(true);
  }
  function toggle(id: string) {
    setError(null);
    setSelected((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : cur.length >= slots ? cur : [...cur, id]));
  }
  function save(e: React.FormEvent) {
    e.preventDefault();
    start(async () => {
      const r = await saveBenefits(selected);
      if (r.ok) {
        setSaved(selected);
        setOpen(false);
      } else setError(r.message);
    });
  }

  return (
    <>
      <section className="card perk-hud" aria-label="Perk slots">
        <div className="perk-count">
          <span className="fl">Perk slots</span>
          <span className="fv num">{count} of {slots}</span>
          <span className="fc">{canChange ? "Slots come with your plan." : "You can change perks next month."}</span>
        </div>
        <ul className="perk-pips" aria-label={`${saved.length} of ${slots} picked`}>
          {Array.from({ length: slots }, (_, i) => {
            const id = saved[i];
            return id ? <li key={id} className="pip on" style={{ "--i": i } as CSSProperties}><PerkIcon id={id} /></li> : <li key={`e${i}`} className="pip" />;
          })}
        </ul>
        <button type="button" className="btn dark sm" onClick={edit} disabled={!canChange}>Change perks</button>
      </section>
      <ul className="gcards" aria-label="Perks">
        {items.map((b, i) => {
          const on = saved.includes(b.id);
          const kind = on ? "Picked" : b.trial ? `Trial until ${b.trial}` : b.soon ? "Coming soon" : b.locked ? `Needs ${b.minPlan}` : "Available";
          const tier = planTier(b.minPlan);
          return (
            <li key={b.id} className="gslot" style={{ "--i": i } as CSSProperties}>
              <GachaCard
                tier={tiers[tier] ?? "common"}
                stage={`${b.minPlan} plan`}
                name={b.name}
                icon={iconPath(b.id)}
                kind={kind}
                text={b.description}
                no={`${String(i + 1).padStart(2, "0")}/${String(items.length).padStart(2, "0")}`}
                mark={rarityMark(tier)}
                markLabel={`${b.minPlan} plan`}
                picked={on}
                dim={!on && !b.trial && (b.locked || b.soon)}
              />
            </li>
          );
        })}
      </ul>
      <Sheet
        open={open}
        onClose={() => setOpen(false)}
        title="Change perks"
        description={<span aria-live="polite"><b className="num" style={{ color: "var(--ink)", fontWeight: 600 }}>{selected.length} of {slots}</b> picked. Higher plans unlock more.</span>}
        onSubmit={save}
        footer={
          <>
            {error && <span className="form-error" role="alert">{error}</span>}
            <button type="button" className="btn sm" onClick={() => setOpen(false)}>Cancel</button>
            <button type="submit" className="btn dark sm" disabled={!dirty || pending}>{pending ? "Saving…" : "Save perks"}</button>
          </>
        }
      >
        <fieldset className="stack" style={{ border: 0, margin: 0, padding: 0, gap: 10 }}>
          <legend className="sr">Perks</legend>
          {items.map((b) => {
            const on = selected.includes(b.id);
            const blocked = b.locked || b.soon || (!on && full);
            return (
              <label key={b.id} className={`benefit${on ? " on" : ""}${b.locked || b.soon ? " locked" : ""}`} style={!b.locked && !b.soon && blocked ? { opacity: 0.6, cursor: "not-allowed" } : undefined}>
                <input type="checkbox" checked={on} disabled={blocked} onChange={() => toggle(b.id)} />
                <PerkIcon id={b.id} />
                <span className="b-body">
                  <b>{b.name}</b>
                  <Tag b={b} />
                  <span className="d">{b.description}</span>
                </span>
              </label>
            );
          })}
        </fieldset>
      </Sheet>
    </>
  );
}
