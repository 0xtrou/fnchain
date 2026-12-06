"use client";

import { useState, useTransition } from "react";
import { decideApproval } from "@/app/app/actions";

/** Approve or deny one pending request. The CLI waits and continues on its own. */
export function ApprovalDecision({ id }: { id: string }) {
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();
  const [choice, setChoice] = useState<"approve" | "deny" | null>(null);

  function go(decision: "approve" | "deny") {
    setChoice(decision);
    setError(null);
    start(async () => {
      const r = await decideApproval(id, decision);
      if (!r.ok) setError(r.message);
    });
  }

  return (
    <>
      {error && <p className="auth-err" role="alert">{error}</p>}
      <div className="auth-actions">
        <button type="button" className="btn dark" onClick={() => go("approve")} disabled={pending}>{pending && choice === "approve" ? "Approving…" : "Approve"}</button>
        <button type="button" className="auth-quiet" onClick={() => go("deny")} disabled={pending}>{pending && choice === "deny" ? "Denying…" : "Deny"}</button>
      </div>
    </>
  );
}
