// Real client: one small typed wrapper per Worker (auth, billing, read). Server code only.
import { errorFromResponse } from "./errors";
import type { Backend } from "./types";

type Init = { method?: string; token?: string; body?: unknown };

async function call<T>(base: string, path: string, init: Init = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json" };
  if (init.token) headers.Authorization = `Bearer ${init.token}`;
  if (init.body !== undefined) headers["Content-Type"] = "application/json";
  const res = await fetch(`${base}${path}`, {
    method: init.method ?? "GET",
    headers,
    body: init.body === undefined ? undefined : JSON.stringify(init.body),
    cache: "no-store",
  });
  if (!res.ok) throw await errorFromResponse(res);
  if (res.status === 204) return undefined as T;
  return (await res.json()) as T;
}

export type Origins = { auth: string; billing: string; read: string };

export function createHttpBackend(o: Origins): Backend {
  const auth = <T>(path: string, init?: Init) => call<T>(o.auth, path, init);
  const bill = <T>(path: string, init?: Init) => call<T>(o.billing, path, init);
  const read = <T>(path: string, init?: Init) => call<T>(o.read, path, init);
  const enc = encodeURIComponent;

  return {
    magicLink: (body) => auth("/v1/auth/magic-link", { method: "POST", body }),
    verify: (body) => auth("/v1/auth/verify", { method: "POST", body }),
    logout: (token) => auth("/v1/auth/logout", { method: "POST", token }),
    providers: () => auth("/v1/auth/providers"),
    passkeyLoginOptions: () => auth("/v1/auth/passkey/options", { method: "POST", body: {} }),
    passkeyLoginVerify: (body) => auth("/v1/auth/passkey/verify", { method: "POST", body }),
    passkeyRegisterOptions: (token) => auth("/v1/passkeys/options", { method: "POST", token, body: {} }),
    passkeyRegister: (token, body) => auth("/v1/passkeys", { method: "POST", token, body }),
    listPasskeys: (token) => auth("/v1/passkeys", { token }),
    deletePasskey: (token, id) => auth(`/v1/passkeys/${enc(id)}`, { method: "DELETE", token }),
    me: (token) => auth("/v1/me", { token }),
    updateMe: (token, body) => auth("/v1/me", { method: "PATCH", token, body }),
    listKeys: (token) => auth("/v1/keys", { token }),
    createKey: (token, body) => auth("/v1/keys", { method: "POST", token, body }),
    rollKey: (token, id) => auth(`/v1/keys/${enc(id)}/roll`, { method: "POST", token }),
    revokeKey: (token, id) => auth(`/v1/keys/${enc(id)}`, { method: "DELETE", token }),

    oauthInfo: (token, p) => auth(`/v1/oauth/authorize-info?${new URLSearchParams(Object.entries(p).filter(([, v]) => v) as [string, string][])}`, { token }),
    oauthDecide: (token, body) => auth("/v1/oauth/authorize", { method: "POST", token, body }),
    listConnections: (token) => auth("/v1/connections", { token }),
    updateConnection: (token, id, body) => auth(`/v1/connections/${enc(id)}`, { method: "PATCH", token, body }),
    revokeConnection: (token, id) => auth(`/v1/connections/${enc(id)}`, { method: "DELETE", token }),

    payLink: (t) => bill(`/v1/pay/${enc(t)}`),
    payCheckout: (t) => bill(`/v1/pay/${enc(t)}/checkout`, { method: "POST" }),

    billing: (token) => bill("/v1/billing", { token }),
    quote: (token, body) => bill("/v1/billing/quote", { method: "POST", token, body }),
    checkout: (token, body) => bill("/v1/billing/checkout", { method: "POST", token, body }),
    topup: (token, body) => bill("/v1/billing/topup", { method: "POST", token, body }),
    setCap: (token, body) => bill("/v1/billing/cap", { method: "PUT", token, body }),
    cancel: (token) => bill("/v1/billing/cancel", { method: "POST", token }),
    orders: (token) => bill("/v1/billing/orders", { token }),
    setBenefits: (token, body) => bill("/v1/benefits", { method: "PUT", token, body }),
    pull: (token, body) => bill("/v1/draws/pull", { method: "POST", token, body }),
    drawHistory: (token) => bill("/v1/draws/history", { token }),

    usage: (token, q) => read(`/v1/usage?days=${q.days}&mode=${q.mode}`, { token }),
    usageCalls: (token, q) => read(`/v1/usage/calls?limit=${q.limit}&mode=${q.mode}`, { token }),
  };
}
