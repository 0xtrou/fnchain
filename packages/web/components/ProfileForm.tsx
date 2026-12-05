"use client";

import { useState, useTransition } from "react";
import { saveProfile } from "@/app/app/actions";

export function ProfileForm({ name: initial, email }: { name: string | null; email: string }) {
  const [name, setName] = useState(initial ?? "");
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [pending, start] = useTransition();
  function submit(e: React.FormEvent) {
    e.preventDefault();
    start(async () => {
      const r = await saveProfile(name);
      setMsg(r.ok ? { ok: true, text: "Saved." } : { ok: false, text: r.message });
    });
  }
  return (
    <form onSubmit={submit} className="stack" style={{ gap: 16 }}>
      <div className="form-grid m-1col">
        <div className="field">
          <label htmlFor="pn">Name</label>
          <input id="pn" className="input" value={name} onChange={(e) => setName(e.target.value)} maxLength={80} autoComplete="name" placeholder="Your name" />
        </div>
        <div className="field">
          <label htmlFor="pe">Email</label>
          <input id="pe" className="input" value={email} readOnly aria-describedby="pe-h" />
          <span id="pe-h" className="hint">You sign in with this address.</span>
        </div>
      </div>
      <div className="form-actions" style={{ alignItems: "center" }}>
        {msg && <span className={msg.ok ? "faint" : "form-error"} role={msg.ok ? "status" : "alert"} style={{ fontSize: 13 }}>{msg.text}</span>}
        <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Saving…" : "Save"}</button>
      </div>
    </form>
  );
}
