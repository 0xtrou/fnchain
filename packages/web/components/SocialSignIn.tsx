"use client";

import { useRouter } from "next/navigation";
import { useState } from "react";
import { passkeyFinish, passkeyStart } from "@/app/signin/actions";
import { getAssertion, usePasskeySupport, webauthnError } from "@/lib/webauthn";
import { ProviderLogo } from "./ProviderLogo";

export type SocialLink = { id: "google" | "apple" | "x"; label: string; href: string };

/** One compact row of square sign-in buttons: the providers that are on, then passkey. */
export function SocialSignIn({ links, next }: { links: SocialLink[]; next: string }) {
  const router = useRouter();
  const passkey = usePasskeySupport();
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  async function signInWithPasskey() {
    setBusy(true);
    setError(null);
    try {
      const start = await passkeyStart();
      if (!start.options) return setError(start.error ?? "Passkey sign-in is not available.");
      const assertion = await getAssertion(start.options);
      if (!assertion) return;
      const done = await passkeyFinish(assertion, next);
      if (done.next) router.replace(done.next);
      else setError(done.error ?? "Could not sign you in with this passkey.");
    } catch (e) {
      setError(webauthnError(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="stack" style={{ gap: 10 }}>
      <div className="auth-row" role="group" aria-label="Sign in with">
        {links.map((l) => (
          <a key={l.id} href={l.href} className="auth-btn" aria-label={`Continue with ${l.label}`} title={l.label}>
            <ProviderLogo id={l.id} />
          </a>
        ))}
        <button type="button" className="auth-btn" onClick={signInWithPasskey} disabled={busy || passkey === false} aria-label="Sign in with a passkey" title="Passkey">
          <ProviderLogo id="passkey" />
        </button>
      </div>
      {error && (
        <span className="err" role="alert" style={{ textAlign: "center" }}>
          {error}
        </span>
      )}
    </div>
  );
}
