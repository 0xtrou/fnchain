"use client";

import { useState, useTransition } from "react";
import { decide } from "@/app/oauth/authorize/actions";
import type { OAuthParams } from "@/lib/api/types";
import { ScopeDetails, ScopeList, SpendLimit, type Scope } from "./ConsentParts";

export function ConsentForm({ params, clientName, scopes, verified, warning, host }: { params: OAuthParams; clientName: string; scopes: Scope[]; verified: boolean; warning: string | null; host: string }) {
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
    <>
      <div className="auth-body">
        <ScopeList scopes={scopes} />
        <SpendLimit clientName={clientName} value={limit} onChange={setLimit} />
        {/* The destination is always shown. "Verified" says where the app's metadata is hosted, not who runs it. */}
        {verified ? (
          <p className="auth-note" role="note">
            Continue only if you started this. You go to <b className="mono">{host}</b> next.
          </p>
        ) : (
          <p className="auth-note warn" role="note">
            {warning ?? "This app is not verified."} Continue only if you started this. You go to <b className="mono">{host}</b> next.
          </p>
        )}
        <ScopeDetails scopes={scopes} />
      </div>
      {error && <p className="auth-err center" role="alert">{error}</p>}
      <div className="auth-actions">
        <button type="button" className="btn dark" onClick={() => go("allow")} disabled={pending}>{pending && choice === "allow" ? "Allowing…" : `Allow ${clientName}`}</button>
        <button type="button" className="auth-quiet" onClick={() => go("deny")} disabled={pending}>{pending && choice === "deny" ? "Cancelling…" : "Cancel"}</button>
      </div>
    </>
  );
}
