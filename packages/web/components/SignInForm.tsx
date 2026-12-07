"use client";

import { useActionState, useEffect, useRef, useState } from "react";
import { sendMagicLink, type SignInState } from "@/app/signin/actions";
import { AuthHead, AuthIcon } from "./AuthCard";
import { SocialSignIn, type SocialLink } from "./SocialSignIn";
import { Turnstile } from "./Turnstile";
import { TURNSTILE_FIELD } from "@/lib/turnstile";

/** The whole sign-in card: email link first, then the other ways in. After sending, only the "check your email" state. */
export function SignInForm({ next, initialError, links, siteKey }: { next: string; initialError?: string; links: SocialLink[]; siteKey?: string }) {
  const [state, action, pending] = useActionState<SignInState, FormData>(sendMagicLink, initialError ? { error: initialError } : {});
  // One Turnstile check serves the email form and the social buttons. A token works once, so
  // every answer from the server (sent or error) asks the widget for a new one.
  const [token, setToken] = useState<string | null>(null);
  const [resetKey, setResetKey] = useState(0);
  const answered = useRef(state);
  useEffect(() => {
    if (answered.current === state) return;
    answered.current = state;
    setResetKey((k) => k + 1);
  }, [state]);
  if (state.sent) {
    return (
      <div className="auth-body" role="status">
        <AuthHead
          icon={<AuthIcon name="mail" />}
          title="Check your email"
          sub={
            <>
              We sent a sign-in link to <b>{state.sent.email}</b>. It works once.
            </>
          }
        />
        {state.sent.devLink && (
          <p className="auth-dev">
            Dev mode: <a href={state.sent.devLink}>open the sign-in link</a>
          </p>
        )}
        <div className="auth-actions">
          <a className="auth-quiet" href={`/signin?next=${encodeURIComponent(next)}`}>Use a different email</a>
        </div>
      </div>
    );
  }
  return (
    <>
      <AuthHead title="Sign in or create an account" />
      <form action={action} className="auth-body">
        <input type="hidden" name="next" value={next} />
        <input type="hidden" name={TURNSTILE_FIELD} value={token ?? ""} />
        <div className="auth-field">
          <label htmlFor="email">Work email</label>
          <input id="email" name="email" className="input" type="email" autoComplete="email" placeholder="you@company.com" required aria-invalid={state.error ? true : undefined} aria-describedby={state.error ? "email-err" : undefined} />
          {state.error && (
            <span id="email-err" className="auth-err" role="alert">
              {state.error}
            </span>
          )}
        </div>
        {siteKey && <Turnstile siteKey={siteKey} onToken={setToken} resetKey={resetKey} />}
        <div className="auth-actions">
          <button type="submit" className="btn dark" disabled={pending}>
            {pending ? "Sending…" : "Email me a sign-in link"}
          </button>
        </div>
      </form>
      <div className="auth-or">or</div>
      <SocialSignIn links={links} next={next} token={token} />
    </>
  );
}
