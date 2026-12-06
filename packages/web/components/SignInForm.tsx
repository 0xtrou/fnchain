"use client";

import { useActionState } from "react";
import { sendMagicLink, type SignInState } from "@/app/signin/actions";

export function SignInForm({ next, initialError }: { next: string; initialError?: string }) {
  const [state, action, pending] = useActionState<SignInState, FormData>(sendMagicLink, initialError ? { error: initialError } : {});
  if (state.sent) {
    return (
      <div className="stack" style={{ gap: 14 }} role="status">
        <p>
          We sent a sign-in link to <b style={{ fontWeight: 600 }}>{state.sent.email}</b>. It works once.
        </p>
        {state.sent.devLink && (
          <p className="notice">
            Dev mode:{" "}
            <a href={state.sent.devLink} style={{ textDecoration: "underline", wordBreak: "break-all" }}>
              open the sign-in link
            </a>
          </p>
        )}
      </div>
    );
  }
  return (
    <form action={action} className="stack" style={{ gap: 20 }}>
      <input type="hidden" name="next" value={next} />
      <div className="field">
        <label htmlFor="email">Work email</label>
        <input id="email" name="email" className="input" type="email" autoComplete="email" placeholder="you@company.com" required aria-describedby={state.error ? "email-err" : undefined} />
        {state.error && (
          <span id="email-err" className="err" role="alert">
            {state.error}
          </span>
        )}
      </div>
      <button type="submit" className="btn dark block" disabled={pending}>
        {pending ? "Sending…" : "Email me a sign-in link"}
      </button>
    </form>
  );
}
