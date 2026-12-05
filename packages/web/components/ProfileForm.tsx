"use client";

import { useState, useTransition } from "react";
import { saveProfile } from "@/app/app/actions";
import { Sheet } from "./Sheet";

export function ProfileForm({ name: initial, email }: { name: string | null; email: string }) {
  const [saved, setSaved] = useState(initial ?? "");
  const [name, setName] = useState(saved);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();

  function edit() {
    setName(saved);
    setError(null);
    setOpen(true);
  }
  function submit(e: React.FormEvent) {
    e.preventDefault();
    start(async () => {
      const r = await saveProfile(name);
      if (r.ok) {
        setSaved(name);
        setOpen(false);
      } else setError(r.message);
    });
  }

  return (
    <>
      <dl className="kv">
        <div><dt>Name</dt><dd>{saved || <span className="muted">Not set</span>}</dd></div>
        <div><dt>Email</dt><dd>{email}</dd></div>
      </dl>
      <div className="form-actions">
        <button type="button" className="btn sm" onClick={edit}>Edit profile</button>
      </div>
      <Sheet
        open={open}
        onClose={() => setOpen(false)}
        title="Edit profile"
        onSubmit={submit}
        footer={
          <>
            {error && <span className="form-error" role="alert">{error}</span>}
            <button type="button" className="btn sm" onClick={() => setOpen(false)}>Cancel</button>
            <button type="submit" className="btn dark sm" disabled={pending}>{pending ? "Saving…" : "Save"}</button>
          </>
        }
      >
        <div className="field">
          <label htmlFor="pn">Name</label>
          <input id="pn" className="input" value={name} onChange={(e) => setName(e.target.value)} maxLength={80} autoComplete="name" placeholder="Your name" autoFocus />
        </div>
        <div className="field">
          <label htmlFor="pe">Email</label>
          <input id="pe" className="input" value={email} readOnly aria-describedby="pe-h" />
          <span id="pe-h" className="hint">You sign in with this address.</span>
        </div>
      </Sheet>
    </>
  );
}
