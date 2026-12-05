"use client";

import { useState, useTransition } from "react";
import { saveBenefits } from "@/app/app/actions";

export type BenefitView = { id: string; name: string; description: string; minPlan: string; locked: boolean; soon: boolean };

export function BenefitsPicker({ items, slots, selected: initial, canChange }: { items: BenefitView[]; slots: number; selected: string[]; canChange: boolean }) {
  const [selected, setSelected] = useState<string[]>(initial);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [pending, start] = useTransition();
  const dirty = selected.length !== initial.length || selected.some((s) => !initial.includes(s));
  const full = selected.length >= slots;

  function toggle(id: string) {
    setMsg(null);
    setSelected((cur) => (cur.includes(id) ? cur.filter((x) => x !== id) : cur.length >= slots ? cur : [...cur, id]));
  }
  function save() {
    start(async () => {
      const r = await saveBenefits(selected);
      setMsg(r.ok ? { ok: true, text: "Perks saved." } : { ok: false, text: r.message });
    });
  }

  return (
    <>
      <div className="row" style={{ justifyContent: "space-between", gap: 12, flexWrap: "wrap" }}>
        <p className="muted" style={{ fontSize: 14 }} aria-live="polite">
          <b className="num" style={{ color: "var(--ink)", fontWeight: 600 }}>{selected.length} of {slots}</b> picked
          {!canChange && " · You can change perks next month"}
        </p>
        <div className="row" style={{ gap: 8 }}>
          {msg && <span className={msg.ok ? "faint" : "form-error"} role={msg.ok ? "status" : "alert"} style={{ fontSize: 13 }}>{msg.text}</span>}
          <button type="button" className="btn dark sm" onClick={save} disabled={!dirty || pending || !canChange}>{pending ? "Saving…" : "Save perks"}</button>
        </div>
      </div>
      <fieldset className="benefit-grid" style={{ border: 0, margin: 0, padding: 0 }} disabled={!canChange}>
        <legend className="sr">Perks</legend>
        {items.map((b) => {
          const on = selected.includes(b.id);
          const blocked = b.locked || b.soon || (!on && full);
          return (
            <label key={b.id} className={`benefit${on ? " on" : ""}${b.locked || b.soon ? " locked" : ""}`} style={!b.locked && !b.soon && blocked ? { opacity: 0.6, cursor: "not-allowed" } : undefined}>
              <input type="checkbox" checked={on} disabled={blocked} onChange={() => toggle(b.id)} />
              <span>
                <b>{b.name}</b>
                {b.soon ? <span className="badge" style={{ marginLeft: 8 }}>Coming soon</span> : b.locked && <span className="badge" style={{ marginLeft: 8 }}>{b.minPlan} plan</span>}
                <span className="d">{b.description}</span>
              </span>
            </label>
          );
        })}
      </fieldset>
    </>
  );
}
