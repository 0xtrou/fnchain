"use client";

import { useState, useTransition } from "react";
import { saveBenefits } from "@/app/app/actions";
import { Sheet } from "./Sheet";

export type BenefitView = { id: string; name: string; description: string; minPlan: string; locked: boolean; soon: boolean };

function Tag({ b }: { b: BenefitView }) {
  if (b.soon) return <span className="badge" style={{ marginLeft: 8 }}>Coming soon</span>;
  if (b.locked) return <span className="badge" style={{ marginLeft: 8 }}>{b.minPlan} plan</span>;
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
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
        <p className="muted" style={{ fontSize: 14 }}>
          <b className="num" style={{ color: "var(--ink)", fontWeight: 600 }}>{saved.length} of {slots}</b> picked
          {!canChange && " · You can change perks next month"}
        </p>
        <button type="button" className="btn dark sm" onClick={edit} disabled={!canChange}>Change perks</button>
      </div>
      <ul className="benefit-grid" style={{ listStyle: "none", margin: 0, padding: 0 }}>
        {items.map((b) => {
          const on = saved.includes(b.id);
          return (
            <li key={b.id} className={`benefit static${on ? " on" : ""}${b.locked || b.soon ? " locked" : ""}`}>
              <span>
                <b>{b.name}</b>
                {on ? <span className="badge ok" style={{ marginLeft: 8 }}>Picked</span> : <Tag b={b} />}
                <span className="d">{b.description}</span>
              </span>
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
                <span>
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
