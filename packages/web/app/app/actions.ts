"use server";

import { revalidatePath } from "next/cache";
import { cookies } from "next/headers";
import { redirect } from "next/navigation";
import { backend, sessionToken } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import { SESSION_COOKIE, SIGNED_IN_HINT_COOKIE } from "@/lib/api/session";
import type { Backend, BillingPeriod, BillingState, DrawState, KeyMode, PasskeyAttestation, PlanChangeQuote, Pull, Quote, TicketThread } from "@/lib/api/types";
import { toMc } from "@/lib/credits";

export type Result<T> = { ok: true; data: T } | { ok: false; message: string; field?: string };

const fail = (message: string): Result<never> => ({ ok: false, message });

/** Runs a signed-in call. Errors become a result the form can show. A 401 sends the person to sign in. */
async function run<T>(fn: (api: Backend, token: string) => Promise<T>): Promise<Result<T>> {
  const token = await sessionToken();
  if (!token) redirect("/signin");
  let unauthorized = false;
  let out: Result<T>;
  try {
    out = { ok: true, data: await fn(backend(), token) };
  } catch (e) {
    if (isApiError(e)) {
      unauthorized = e.unauthorized;
      out = { ok: false, message: e.message, field: e.field };
    } else {
      out = fail("Something went wrong. Try again.");
    }
  }
  if (unauthorized) redirect("/signin");
  return out;
}

const refresh = () => revalidatePath("/app", "layout");

export async function saveProfile(name: string) {
  const r = await run((api, t) => api.updateMe(t, { name: name.trim() === "" ? null : name }));
  if (r.ok) refresh();
  return r;
}
export async function saveConnectionLimit(id: string, cents: number | null) {
  const r = await run((api, t) => api.updateConnection(t, id, { daily_limit_usd_cents: cents }));
  if (r.ok) refresh();
  return r;
}
export async function disconnectApp(id: string) {
  const r = await run((api, t) => api.revokeConnection(t, id));
  if (r.ok) refresh();
  return r;
}

export async function createKey(name: string, mode: KeyMode) {
  const r = await run((api, t) => api.createKey(t, { name, mode }));
  if (r.ok) refresh();
  return r;
}
export async function rollKey(id: string) {
  const r = await run((api, t) => api.rollKey(t, id));
  if (r.ok) refresh();
  return r;
}
export async function revokeKey(id: string) {
  const r = await run((api, t) => api.revokeKey(t, id));
  if (r.ok) refresh();
  return r;
}

export async function passkeyOptions() {
  return run((api, t) => api.passkeyRegisterOptions(t));
}
export async function addPasskey(input: PasskeyAttestation) {
  const r = await run((api, t) => api.passkeyRegister(t, input));
  if (r.ok) revalidatePath("/account/security");
  return r;
}
export async function removePasskey(id: string) {
  const r = await run((api, t) => api.deletePasskey(t, id));
  if (r.ok) revalidatePath("/account/security");
  return r;
}

export async function getQuote(plan_id: string, billing: BillingPeriod): Promise<Result<Quote>> {
  return run((api, t) => api.quote(t, { plan_id, billing }));
}

/** Creates the order and sends the browser to the payment page. Returns only on error. */
export async function startCheckout(plan_id: string, billing: BillingPeriod): Promise<Result<never>> {
  const r = await run((api, t) => api.checkout(t, { plan_id, billing }));
  if (!r.ok) return r;
  redirect(r.data.checkout_url);
}
/** Top up `credits` whole credits. */
export async function startTopup(credits: number): Promise<Result<never>> {
  const r = await run((api, t) => api.topup(t, { credits: toMc(credits) }));
  if (!r.ok) return r;
  redirect(r.data.checkout_url);
}

/** The price of a plan change for a subscriber: what an upgrade charges today, or when a downgrade starts. */
export async function getPlanChangeQuote(plan_id: string, billing: BillingPeriod): Promise<Result<PlanChangeQuote>> {
  return run((api, t) => api.planChangeQuote(t, { plan_id, billing }));
}

/** Change the plan of the subscription the account has (no new checkout). */
export async function changePlan(plan_id: string, billing: BillingPeriod): Promise<Result<BillingState>> {
  const r = await run((api, t) => api.changePlan(t, { plan_id, billing }));
  if (r.ok) refresh();
  return r;
}

/** Keep the current plan: drop the downgrade scheduled for the next renewal. */
export async function cancelScheduledChange(): Promise<Result<BillingState>> {
  const r = await run((api, t) => api.cancelScheduledChange(t));
  if (r.ok) refresh();
  return r;
}

export async function cancelSubscription(): Promise<Result<BillingState>> {
  const r = await run((api, t) => api.cancel(t));
  if (r.ok) refresh();
  return r;
}
export async function saveBenefits(selected: string[]): Promise<Result<BillingState>> {
  const r = await run((api, t) => api.setBenefits(t, { selected }));
  if (r.ok) refresh();
  return r;
}
export async function pullDraws(count: number): Promise<Result<{ pulls: Pull[]; draws: DrawState }>> {
  const r = await run((api, t) => api.pull(t, { count }));
  if (r.ok) refresh();
  return r;
}

export async function logout() {
  const token = await sessionToken();
  if (token) {
    try {
      await backend().logout(token);
    } catch {
      // the cookie is cleared either way
    }
  }
  const jar = await cookies();
  jar.delete(SESSION_COOKIE);
  jar.delete(SIGNED_IN_HINT_COOKIE);
  // The analytics marker (DEC-073): the page removes it and forgets the account in this browser.
  redirect("/#signed_out");
}

// Feedback tickets (ADR-032). They only change the Feedback page, so only that page is refreshed.
export async function replyToTicket(id: string, body: string): Promise<Result<TicketThread>> {
  const r = await run((api, t) => api.feedbackReply(t, id, { body }));
  if (r.ok) revalidatePath("/app/feedback");
  return r;
}
export async function setTicketStatus(id: string, status: "open" | "closed"): Promise<Result<TicketThread>> {
  const r = await run((api, t) => api.feedbackSetStatus(t, id, { status }));
  if (r.ok) revalidatePath("/app/feedback");
  return r;
}
export async function markTicketRead(id: string) {
  const r = await run((api, t) => api.feedbackRead(t, id));
  if (r.ok) revalidatePath("/app/feedback");
  return r;
}

/** Approve or deny a change the Snapfzz CLI asked for (ADR-036). */
export async function decideApproval(id: string, decision: "approve" | "deny") {
  const r = await run((api, t) => api.decideApproval(t, id, decision));
  if (r.ok) refresh();
  return r;
}
