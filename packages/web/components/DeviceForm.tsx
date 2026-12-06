"use client";

import { useState, useTransition } from "react";
import { decideDevice } from "@/app/device/actions";
import { AuthHead, AuthIcon } from "./AuthCard";
import { ScopeDetails, ScopeList, SpendLimit, type Scope } from "./ConsentParts";

/** Allow or deny a device sign-in after checking that the code matches the terminal. */
export function DeviceForm({ code, clientName, scopes }: { code: string; clientName: string; scopes: Scope[] }) {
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
      <div role="status">
        {done === "allowed" ? (
          <AuthHead icon={<AuthIcon name="check" tone="ok" />} title="You're signed in" sub="Go back to your terminal. The CLI carries on by itself." />
        ) : (
          <AuthHead icon={<AuthIcon name="x" />} title="Sign-in cancelled" sub="Nothing changed. You can close this page." />
        )}
      </div>
    );
  }

  return (
    <>
      <AuthHead title="Check this code matches your terminal" />
      <div className="auth-body">
        <p className="auth-code" aria-label="Code">{code}</p>
        <p className="auth-note" role="note">
          Allow only if you ran <b className="mono">snapfzz auth login</b> yourself.
        </p>
        <ScopeList scopes={scopes} />
        <SpendLimit clientName={clientName} value={limit} onChange={setLimit} />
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
