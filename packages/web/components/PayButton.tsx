"use client";

import { useActionState } from "react";
import { startPayment, type PayState } from "@/app/pay/[token]/actions";

export function PayButton({ token, label }: { token: string; label: string }) {
  const [state, action, pending] = useActionState<PayState, FormData>(startPayment.bind(null, token), {});
  return (
    <form action={action} className="stack" style={{ gap: 10 }}>
      <button type="submit" className="btn dark block" style={{ height: 48, fontSize: 15 }} disabled={pending}>
        {pending ? "Opening checkout…" : label}
      </button>
      {state.error && <span className="form-error" role="alert">{state.error}</span>}
    </form>
  );
}
