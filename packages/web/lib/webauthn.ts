// Browser helpers for passkeys: base64url in and out of the WebAuthn API.
// The auth Worker sends and expects base64url strings; the browser works in ArrayBuffers.
import { useSyncExternalStore } from "react";
import type { PasskeyAssertion, PasskeyAttestation, PasskeyLoginOptions, PasskeyRegisterOptions } from "./api/types";

export function fromB64url(s: string): ArrayBuffer {
  const b64 = s.replace(/-/g, "+").replace(/_/g, "/").padEnd(Math.ceil(s.length / 4) * 4, "=");
  const bin = atob(b64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

export function toB64url(buf: ArrayBuffer): string {
  let bin = "";
  for (const b of new Uint8Array(buf)) bin += String.fromCharCode(b);
  return btoa(bin).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

export function passkeysSupported(): boolean {
  return typeof window !== "undefined" && typeof window.PublicKeyCredential === "function";
}

const noSubscribe = () => () => {};
/** Whether this browser can use passkeys; null during server rendering, when it is not known yet. */
export function usePasskeySupport(): boolean | null {
  return useSyncExternalStore<boolean | null>(noSubscribe, passkeysSupported, () => null);
}

const uv = (v: string): UserVerificationRequirement => (v === "required" || v === "discouraged" ? v : "preferred");

/** Ask the browser for a passkey that signs the challenge. Returns null when the person cancels. */
export async function getAssertion(o: PasskeyLoginOptions): Promise<PasskeyAssertion | null> {
  const cred = (await navigator.credentials.get({
    publicKey: { challenge: fromB64url(o.challenge), rpId: o.rp_id, timeout: o.timeout_ms, userVerification: uv(o.user_verification) },
  })) as PublicKeyCredential | null;
  if (!cred) return null;
  const r = cred.response as AuthenticatorAssertionResponse;
  return {
    id: cred.id,
    raw_id: toB64url(cred.rawId),
    type: "public-key",
    response: {
      client_data_json: toB64url(r.clientDataJSON),
      authenticator_data: toB64url(r.authenticatorData),
      signature: toB64url(r.signature),
      user_handle: r.userHandle ? toB64url(r.userHandle) : null,
    },
  };
}

/** Ask the browser to create a passkey for this account. Returns null when the person cancels. */
export async function createCredential(o: PasskeyRegisterOptions, name: string): Promise<PasskeyAttestation | null> {
  const cred = (await navigator.credentials.create({
    publicKey: {
      challenge: fromB64url(o.challenge),
      rp: { id: o.rp_id, name: o.rp_name },
      user: { id: fromB64url(o.user.id), name: o.user.name, displayName: o.user.display_name },
      pubKeyCredParams: [
        { type: "public-key", alg: -7 },
        { type: "public-key", alg: -257 },
      ],
      timeout: o.timeout_ms,
      excludeCredentials: o.exclude_credentials.map((id) => ({ type: "public-key" as const, id: fromB64url(id) })),
      authenticatorSelection: { residentKey: "required", userVerification: uv(o.user_verification) },
      attestation: "none",
    },
  })) as PublicKeyCredential | null;
  if (!cred) return null;
  const r = cred.response as AuthenticatorAttestationResponse;
  return {
    name,
    id: cred.id,
    raw_id: toB64url(cred.rawId),
    type: "public-key",
    response: {
      client_data_json: toB64url(r.clientDataJSON),
      attestation_object: toB64url(r.attestationObject),
      transports: typeof r.getTransports === "function" ? r.getTransports() : undefined,
    },
  };
}

/** A short message for a WebAuthn failure, or null when the person just closed the prompt. */
export function webauthnError(e: unknown): string | null {
  if (e instanceof DOMException && (e.name === "NotAllowedError" || e.name === "AbortError")) return null;
  if (e instanceof DOMException && e.name === "InvalidStateError") return "This passkey is already registered.";
  return "Passkey did not work on this device. Try email instead.";
}
