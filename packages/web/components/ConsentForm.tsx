"use client";

import { useState, useTransition } from "react";
import { decide } from "@/app/oauth/authorize/actions";
import type { OAuthParams } from "@/lib/api/types";
import { Check } from "./Icons";

const LIMITS: { label: string; cents: number | null }[] = [
  { label: "$1 a day", cents: 100 },
  { label: "$5 a day", cents: 500 },
  { label: "$25 a day", cents: 2500 },
  { label: "No limit", cents: null },
];

export function ConsentForm({ params, clientName, scopes, verified, warning, host }: { params: OAuthParams; clientName: string; scopes: { id: string; label: string; description: string }[]; verified: boolean; warning: string | null; host: string }) {
  const [limit, setLimit] = useState<number | null>(500);
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const [choice, setChoice] = useState<"allow" | "deny" | null>(null);

  function go(decision: "allow" | "deny") {
    setChoice(decision);
    setError(null);
    start(async () => {
      const r = await decide(params, decision, limit);
      if (r?.error) setError(r.error);
    });
  }

  return (
    <div className="stack" style={{ gap: 20 }}>
      <div>
        <h2 className="consent-sub">This app will be able to</h2>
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
      {/* The destination is always shown. "Verified" says where the app's metadata is hosted, not who runs it. */}
      <p className={verified ? "notice" : "notice warn-box"} role="note">
        {!verified && `${warning ?? "This app is not verified."} `}After you allow, you go to <b className="mono">{host}</b>. Continue only if you started this connection.
      </p>
      {error && <p className="form-error" role="alert">{error}</p>}
      <div className="consent-actions">
        <button type="button" className="btn" onClick={() => go("deny")} disabled={pending}>{pending && choice === "deny" ? "Cancelling…" : "Cancel"}</button>
        <button type="button" className="btn dark" onClick={() => go("allow")} disabled={pending}>{pending && choice === "allow" ? "Allowing…" : `Allow ${clientName}`}</button>
      </div>
    </div>
  );
}
