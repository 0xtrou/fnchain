// Labels for approval requests from the Snapfzz CLI (ADR-036). The auth Worker writes the summary.
import type { Approval, ApprovalStatus } from "./api/types";

export const ACTION_LABELS: Record<string, string> = {
  "keys.create": "Create an API key",
  "keys.roll": "Roll an API key",
  "keys.revoke": "Revoke an API key",
  "connections.update": "Change a daily limit",
  "connections.revoke": "Disconnect an app",
  "passkeys.delete": "Remove a passkey",
  "billing.checkout": "Change plan",
  "billing.topup": "Buy credits",
  "billing.cancel": "Cancel plan",
  "billing.plan_change": "Change plan",
  "billing.plan_change_cancel": "Keep current plan",
};

export const STATUS_LABELS: Record<ApprovalStatus, { label: string; tone: "ok" | "warn" | "bad" | "info" | "" }> = {
  pending: { label: "Waiting for you", tone: "warn" },
  approved: { label: "Approved", tone: "ok" },
  used: { label: "Done", tone: "ok" },
  denied: { label: "Denied", tone: "bad" },
  cancelled: { label: "Cancelled", tone: "" },
  expired: { label: "Expired", tone: "" },
};

export const actionLabel = (a: Approval) => ACTION_LABELS[a.action] ?? a.action;

const FIELD_LABELS: Record<string, string> = {
  name: "Name",
  mode: "Mode",
  id: "Item",
  daily_limit_usd_cents: "Daily limit",
  plan_id: "Plan",
  billing: "Billed every",
  credits: "Credits",
};

/** Payload fields as label and value, for the detail page. */
export function payloadRows(a: Approval): [string, string][] {
  return Object.entries(a.payload).map(([k, v]) => {
    const label = FIELD_LABELS[k] ?? k;
    if (k === "daily_limit_usd_cents") return [label, v === null ? "No limit" : `$${(Number(v) / 100).toFixed(2)}`];
    return [label, String(v)];
  });
}
