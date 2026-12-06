"use client";

import { useState, useTransition } from "react";
import { decideDevice } from "@/app/device/actions";
import { Check } from "./Icons";

const LIMITS: { label: string; cents: number | null }[] = [
  { label: "$1 a day", cents: 100 },
  { label: "$5 a day", cents: 500 },
  { label: "$25 a day", cents: 2500 },
  { label: "No limit", cents: null },
];

/** Allow or deny a device sign-in after checking that the code matches the terminal. */
export function DeviceForm({ code, clientName, scopes }: { code: string; clientName: string; scopes: { id: string; label: string; description: string }[] }) {
  const [limit, setLimit] = useState<number | null>(500);
  const [error, setError] = useState<string | null>(null);
  const [done, setDone] = useState<"allowed" | "denied" | null>(null);
  const [pending, start] = useTransition();
  const [choice, setChoice] = useState<"allow" | "deny" | null>(null);

  function go(decision: "allow" | "deny") {
    setChoice(decision);
    setError(null);
    start(async () => {
      const r = await decideDevice(code, decision, limit);
      if (r.error) setError(r.error);
      if (r.status) setDone(r.status);
    });
  }

  if (done) {
    return (
      <div className="stack" style={{ gap: 8, textAlign: "center" }} role="status">
        <h2 style={{ fontSize: 18, fontWeight: 600 }}>{done === "allowed" ? "You're signed in" : "Sign-in cancelled"}</h2>
        <p className="muted">{done === "allowed" ? "Go back to your terminal. The CLI carries on by itself." : "Nothing changed. You can close this page."}</p>
      </div>
    );
  }

  return (
    <div className="stack" style={{ gap: 20 }}>
      <div>
        <h2 className="consent-sub">{clientName} will be able to</h2>
        <ul className="consent-scopes">
          {scopes.map((s) => (
            <li key={s.id}>
              <Check />
              <span>
                <b>{s.label}</b>
                <span className="muted">{s.description}</span>
              </span>
            </li>
          ))}
        </ul>
      </div>
      <fieldset className="consent-limit">
        <legend className="label">Daily spend limit for {clientName}</legend>
        <div className="seg-l" role="radiogroup" aria-label="Daily spend limit">
          {LIMITS.map((l) => (
            <button key={l.label} type="button" role="radio" aria-checked={limit === l.cents} onClick={() => setLimit(l.cents)}>
              {l.label}
            </button>
          ))}
        </div>
        <span className="hint">Calls stop when it is reached. You can change it later in Connected apps.</span>
      </fieldset>
      <p className="notice" role="note">Allow only if you ran <b className="mono">snapfzz auth login</b> yourself and your terminal shows this code.</p>
      {error && <p className="form-error" role="alert">{error}</p>}
      <div className="consent-actions">
        <button type="button" className="btn" onClick={() => go("deny")} disabled={pending}>{pending && choice === "deny" ? "Cancelling…" : "Cancel"}</button>
        <button type="button" className="btn dark" onClick={() => go("allow")} disabled={pending}>{pending && choice === "allow" ? "Allowing…" : `Allow ${clientName}`}</button>
      </div>
    </div>
  );
}
