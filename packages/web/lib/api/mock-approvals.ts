// FNCHAIN_MOCK=1: approval requests from the Fnchain CLI (ADR-036). Same rules as the auth Worker:
// only a pending request inside its 10 minutes can be decided; an approval then lasts 10 minutes.
import { ApiError } from "./errors";
import type { Approval, Backend } from "./types";

const MIN = 60_000;
const TTL = 10 * MIN;

type Seed = { id: string; action: string; summary: string; payload: Record<string, unknown>; status: Approval["status"]; agoMin: number };
const SEEDS: Seed[] = [
  { id: "apr_7Kd2Qm", action: "keys.create", summary: 'Create a live API key named "ci deploy".', payload: { name: "ci deploy", mode: "live" }, status: "pending", agoMin: 1 },
  { id: "apr_3Hw9Lx", action: "billing.topup", summary: "Buy 5000 credits.", payload: { credits: "5000" }, status: "used", agoMin: 90 },
  { id: "apr_9Pz1Vc", action: "keys.revoke", summary: "Revoke API key key_4Tb8. Calls with it stop working.", payload: { id: "key_4Tb8" }, status: "denied", agoMin: 26 * 60 },
];

export function createApprovalsMock(clock: () => Date, authed: (token: string) => void): Pick<Backend, "listApprovals" | "getApproval" | "decideApproval"> {
  const t0 = clock().getTime();
  type Row = Omit<Approval, "status"> & { stored: Approval["status"]; expiresMs: number };
  const rows: Row[] = SEEDS.map((s) => {
    const created = t0 - s.agoMin * MIN;
    return {
      id: s.id, action: s.action, summary: s.summary, payload: s.payload, stored: s.status,
      connection: { id: "agt_cli01", name: "Fnchain CLI" },
      created_at: new Date(created).toISOString(),
      expiresMs: created + TTL,
      expires_at: new Date(created + TTL).toISOString(),
      decided_at: s.status === "pending" ? null : new Date(created + MIN).toISOString(),
      used_at: s.status === "used" ? new Date(created + 2 * MIN).toISOString() : null,
      url: `/app/approvals/${s.id}`,
    };
  });
  const view = (r: Row): Approval => {
    const { stored, expiresMs, ...rest } = r;
    const live = stored === "pending" || stored === "approved";
    return { ...rest, status: live && expiresMs <= clock().getTime() ? "expired" : stored };
  };
  const find = (id: string) => {
    const r = rows.find((x) => x.id === id);
    if (!r) throw new ApiError(404, { type: "not_found", code: "identity.approval_not_found", message: "No such approval request." });
    return r;
  };
  return {
    async listApprovals(token) {
      authed(token);
      return { approvals: rows.map(view) };
    },
    async getApproval(token, id) {
      authed(token);
      return { approval: view(find(id)) };
    },
    async decideApproval(token, id, decision) {
      authed(token);
      const r = find(id);
      if (view(r).status !== "pending") throw new ApiError(409, { type: "conflict", code: "identity.approval_not_pending", message: "This request was already settled or expired." });
      const now = clock().getTime();
      r.stored = decision === "approve" ? "approved" : "denied";
      r.decided_at = new Date(now).toISOString();
      r.expiresMs = decision === "approve" ? now + TTL : now;
      r.expires_at = new Date(r.expiresMs).toISOString();
      return { approval: view(r) };
    },
  };
}
