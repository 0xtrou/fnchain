// Real client: one small typed wrapper per Worker (auth, billing, read). Server code only.
import { creditString, toMc, toMcOrNull } from "../credits";
import { errorFromResponse } from "./errors";
import { jackpotSpinMc, jackpotStatusMc, type WireSpin, type WireStatus } from "./jackpot-wire";
import type { Backend, Balance, BillingState, LogDetail, LogList, LogQuery, LogRow, Order, PayLink, PlanChangeQuote, Quote, Usage, UsageCall } from "./types";

// The wire carries credit strings (ADR-029); the app holds millicredits. These convert replies.
type Wire = string | number;
type WireBalance = Omit<Balance, "monthly" | "bonus" | "prepaid" | "total"> & {
  monthly: Wire; bonus: Wire; prepaid: Wire; total: Wire;
};
const balanceMc = (b: WireBalance): Balance => ({
  ...b,
  monthly: toMc(b.monthly),
  bonus: toMc(b.bonus),
  prepaid: toMc(b.prepaid),
  total: toMc(b.total),
});
type WireState = Omit<BillingState, "balance" | "test_balance"> & { balance: WireBalance; test_balance: WireBalance };
const stateMc = (s: WireState): BillingState => ({ ...s, balance: balanceMc(s.balance), test_balance: balanceMc(s.test_balance) });
type WithCredits<T, K extends keyof T> = Omit<T, K> & { [P in K]: Wire | null };
const quoteMc = (q: WithCredits<Quote, "credits_month">): Quote => ({ ...q, credits_month: toMc(q.credits_month ?? 0) });
const changeQuoteMc = (q: WithCredits<PlanChangeQuote, "extra_credits">): PlanChangeQuote => ({ ...q, extra_credits: toMc(q.extra_credits ?? 0) });
const orderMc = (o: WithCredits<Order, "credits">): Order => ({ ...o, credits: toMcOrNull(o.credits) });
const linkMc = (l: WithCredits<PayLink, "credits">): PayLink => ({ ...l, credits: toMcOrNull(l.credits) });
const usageMc = (u: { days: { credits: Wire }[]; by_api: { credits: Wire }[]; by_key: { credits: Wire }[]; totals: { credits: Wire } }): Usage => {
  const c = <T extends { credits: Wire }>(x: T) => ({ ...x, credits: toMc(x.credits) });
  return { days: u.days.map(c), by_api: u.by_api.map(c), by_key: u.by_key.map(c), totals: c(u.totals) } as Usage;
};
const callsMc = (r: { calls: (Omit<UsageCall, "credits"> & { credits: Wire })[] }) => ({ calls: r.calls.map((x) => ({ ...x, credits: toMc(x.credits) })) });

type WireLog = Omit<LogRow, "credits"> & { credits: Wire };
const logMc = (r: WireLog): LogRow => ({ ...r, credits: toMc(r.credits) });
const logQuery = (q: LogQuery): string => {
  const p = new URLSearchParams();
  for (const k of ["api", "status", "key", "channel", "mode"] as const) if (q[k]?.length) p.set(k, q[k].join(","));
  for (const k of ["q", "sort", "dir", "cursor"] as const) if (q[k]) p.set(k, q[k]);
  for (const k of ["from", "to", "limit"] as const) if (q[k] !== undefined) p.set(k, String(q[k]));
  return p.size > 0 ? `?${p}` : "";
};

type Init = { method?: string; token?: string; body?: unknown; headers?: Record<string, string> };

async function call<T>(base: string, path: string, init: Init = {}): Promise<T> {
  const headers: Record<string, string> = { Accept: "application/json", ...init.headers };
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

export type Origins = { auth: string; billing: string; read: string; api: string };

export function createHttpBackend(o: Origins): Backend {
  const auth = <T>(path: string, init?: Init) => call<T>(o.auth, path, init);
  const bill = <T>(path: string, init?: Init) => call<T>(o.billing, path, init);
  const read = <T>(path: string, init?: Init) => call<T>(o.read, path, init);
  const gateway = <T>(path: string, init?: Init) => call<T>(o.api, path, init);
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
    deviceInfo: (token, code) => auth(`/v1/oauth/device?code=${enc(code)}`, { token }),
    deviceDecide: (token, body) => auth("/v1/oauth/device", { method: "POST", token, body }),
    listConnections: (token) => auth("/v1/connections", { token }),
    updateConnection: (token, id, body) => auth(`/v1/connections/${enc(id)}`, { method: "PATCH", token, body }),
    revokeConnection: (token, id) => auth(`/v1/connections/${enc(id)}`, { method: "DELETE", token }),
    listApprovals: (token) => auth("/v1/approvals", { token }),
    getApproval: (token, id) => auth(`/v1/approvals/${enc(id)}`, { token }),
    decideApproval: (token, id, decision) => auth(`/v1/approvals/${enc(id)}/${decision}`, { method: "POST", token, body: {} }),

    payLink: async (t) => linkMc(await bill(`/v1/pay/${enc(t)}`)),
    payCheckout: (t) => bill(`/v1/pay/${enc(t)}/checkout`, { method: "POST" }),

    billing: async (token) => stateMc(await bill("/v1/billing", { token })),
    quote: async (token, body) => quoteMc(await bill("/v1/billing/quote", { method: "POST", token, body })),
    checkout: async (token, body) => {
      const r = await bill<{ checkout_url: string; order_id: string; quote: WithCredits<Quote, "credits_month"> }>("/v1/billing/checkout", { method: "POST", token, body });
      return { ...r, quote: quoteMc(r.quote) };
    },
    topup: (token, { credits }) => bill("/v1/billing/topup", { method: "POST", token, body: { credits: creditString(credits) } }),
    cancel: async (token) => stateMc(await bill("/v1/billing/cancel", { method: "POST", token })),
    planChangeQuote: async (token, q) => changeQuoteMc(await bill(`/v1/billing/plan-change/quote?plan_id=${enc(q.plan_id)}&billing=${enc(q.billing)}`, { token })),
    changePlan: async (token, body) => stateMc(await bill("/v1/billing/plan-change", { method: "POST", token, body })),
    cancelScheduledChange: async (token) => stateMc(await bill("/v1/billing/plan-change", { method: "DELETE", token })),
    orders: async (token) => {
      const r = await bill<{ orders: WithCredits<Order, "credits">[] }>("/v1/billing/orders", { token });
      return { orders: r.orders.map(orderMc) };
    },
    setBenefits: async (token, body) => stateMc(await bill("/v1/benefits", { method: "PUT", token, body })),
    pull: (token, body) => bill("/v1/draws/pull", { method: "POST", token, body }),
    drawHistory: (token) => bill("/v1/draws/history", { token }),
    jackpot: async (token) => jackpotStatusMc(await bill<WireStatus>("/v1/jackpot", { token: token ?? undefined })),
    jackpotSpin: async (token, client) => jackpotSpinMc(await bill<WireSpin>("/v1/jackpot/spin", { method: "POST", token, body: {}, headers: client })),

    usage: async (token, q) => usageMc(await read(`/v1/usage?days=${q.days}&mode=${q.mode}`, { token })),
    feedbackTickets: (token, q) => {
      const p = new URLSearchParams(Object.entries(q).filter(([, v]) => v !== undefined && v !== "") as [string, string][]);
      return gateway(`/v1/feedback/tickets${p.size > 0 ? `?${p}` : ""}`, { token });
    },
    feedbackTicket: (token, id) => gateway(`/v1/feedback/tickets/${enc(id)}`, { token }),
    feedbackReply: (token, id, body) => gateway(`/v1/feedback/tickets/${enc(id)}/messages`, { method: "POST", token, body }),
    feedbackSetStatus: (token, id, body) => gateway(`/v1/feedback/tickets/${enc(id)}/status`, { method: "POST", token, body }),
    feedbackRead: (token, id) => gateway(`/v1/feedback/tickets/${enc(id)}/read`, { method: "POST", token }),

    logs: async (token, q) => {
      const r = await read<Omit<LogList, "rows"> & { rows: WireLog[] }>(`/v1/logs${logQuery(q)}`, { token });
      return { ...r, rows: r.rows.map(logMc) };
    },
    logDetail: async (token, id) => {
      const r = await read<Omit<LogDetail, "log"> & { log: WireLog & LogDetail["log"] }>(`/v1/logs/${enc(id)}`, { token });
      return { ...r, log: { ...r.log, credits: toMc(r.log.credits as unknown as Wire) } };
    },
    logsExport: async (token) => {
      const res = await fetch(`${o.read}/v1/logs/export`, { headers: { Authorization: `Bearer ${token}` }, cache: "no-store" });
      if (!res.ok) throw await errorFromResponse(res);
      return res;
    },
    usageCalls: async (token, q) => callsMc(await read(`/v1/usage/calls?limit=${q.limit}&mode=${q.mode}`, { token })),
  };
}
