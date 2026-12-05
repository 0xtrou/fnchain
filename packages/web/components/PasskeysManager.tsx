"use client";

import { useState, useTransition } from "react";
import { addPasskey, passkeyOptions, removePasskey } from "@/app/app/actions";
import type { Passkey } from "@/lib/api/types";
import { formatIsoDay } from "@/lib/pricing";
import { createCredential, usePasskeySupport, webauthnError } from "@/lib/webauthn";
import { Trash } from "./Icons";
import { ProviderLogo } from "./ProviderLogo";

/** A name for a new passkey from the device it was made on. */
function deviceName(): string {
  const ua = navigator.userAgent;
  if (/iPhone|iPad/.test(ua)) return "iPhone or iPad";
  if (/Android/.test(ua)) return "Android";
  if (/Mac/.test(ua)) return "Mac";
  if (/Windows/.test(ua)) return "Windows";
  return "Passkey";
}

export function PasskeysManager({ passkeys }: { passkeys: Passkey[] }) {
  const supported = usePasskeySupport();
  const [error, setError] = useState<string | null>(null);
  const [pending, start] = useTransition();

  function add() {
    setError(null);
    start(async () => {
      try {
        const o = await passkeyOptions();
        if (!o.ok) return setError(o.message);
        const cred = await createCredential(o.data, deviceName());
        if (!cred) return;
        const r = await addPasskey(cred);
        if (!r.ok) setError(r.message);
      } catch (e) {
        setError(webauthnError(e));
      }
    });
  }

  function remove(id: string) {
    setError(null);
    start(async () => {
      const r = await removePasskey(id);
      if (!r.ok) setError(r.message);
    });
  }

  return (
    <div className="stack" style={{ gap: 14 }}>
      {passkeys.length > 0 && (
        <ul className="api-list">
          {passkeys.map((p) => (
            <li key={p.id} style={{ alignItems: "center" }}>
              <span className="row" style={{ gap: 10 }}>
                <span className="logo-tile">
                  <ProviderLogo id="passkey" size={18} />
                </span>
                <span>
                  <b style={{ fontWeight: 500 }}>{p.name}</b>
                  <span className="muted" style={{ display: "block", fontSize: 12 }}>
                    Added {formatIsoDay(p.created_at)} · {p.last_used_at ? `last used ${formatIsoDay(p.last_used_at)}` : "never used"}
                  </span>
                </span>
              </span>
              <button type="button" className="btn sm" onClick={() => remove(p.id)} disabled={pending} aria-label={`Remove ${p.name}`}>
                <Trash /> Remove
              </button>
            </li>
          ))}
        </ul>
      )}
      {supported !== false ? (
        <div>
          <button type="button" className="btn sm" onClick={add} disabled={pending}>
            {pending ? "Waiting for your device…" : "Add a passkey"}
          </button>
        </div>
      ) : (
        <p className="muted" style={{ fontSize: 14 }}>This browser does not support passkeys.</p>
      )}
      {error && (
        <span className="err" role="alert">
          {error}
        </span>
      )}
    </div>
  );
}
