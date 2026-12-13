// account show | account passkeys list | account passkeys remove, feedback list | show | reply | close,
// approvals list | wait | cancel. Adding passkeys stays on the website (it needs the browser's
// authenticator); removing one needs an approval.
import type { App } from "../app";
import { type Approval, explain, waitFor, withApproval } from "../approvals";
import { command } from "../builder";
import { usage } from "../errors";
import { enc, q } from "../http";
import { ago, day, kv, table, time } from "../output";

type Passkey = { id: string; name: string; created_at: string; last_used_at: string | null };

export const show = command<App>("account.show", "1.0.0")
  .summary("Your account: email, name, id and when it was created.")
  .handle(async (_p, app) => {
    const me = await app.api.get<{ account: { id: string; email: string; name: string | null; created_at: string } }>("auth", "/v1/me");
    app.print(me.account, () => kv([["Email", app.c.bold(me.account.email)], ["Name", me.account.name], ["Account", me.account.id], ["Created", day(me.account.created_at)]], app.c), () => me.account.id);
  });

export const passkeys = command<App>("account.passkeys.list", "1.0.0")
  .summary("Passkeys that can sign in to the website.")
  .handle(async (_p, app) => {
    const r = await app.api.get<{ passkeys: Passkey[] }>("auth", "/v1/passkeys");
    app.print(r, () => [table(r.passkeys, [{ head: "ID", get: (k) => app.c.muted(k.id) }, { head: "Name", get: (k) => k.name }, { head: "Added", get: (k) => day(k.created_at) }, { head: "Last used", get: (k) => ago(k.last_used_at) }], app.c), app.c.muted(`Add passkeys on ${new URL("/account/security", app.origins.web)}.`)].join("\n"));
  });

export const removePasskey = command<App>("account.passkeys.remove", "1.0.0")
  .summary("Remove a passkey. Needs approval.")
  .arg("id", "Passkey id from fnchain account passkeys list.")
  .needsApproval()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const r = await withApproval(app, p, "passkeys.delete", { id }, (headers) => app.api.send<{ deleted: boolean }>("auth", `/v1/passkeys/${enc(id)}`, "DELETE", undefined, headers));
    app.print(r, () => `${app.c.ok("✓")} Passkey removed.`);
  });

type Ticket = { id: string; api_id: string | null; kind: string; status: string; http_status: number; last_message_at: string; last_author: string; preview: string; unread: boolean };
type Thread = { ticket: Ticket; messages: { id: string; author: string; body: string; expected: string | null; created_at: string }[] };

export const feedbackList = command<App>("feedback.list", "1.0.0")
  .summary("Feedback your agents sent, as tickets with the team's replies.")
  .flag("status", "string", "Only tickets with this status.", { values: ["open", "answered", "closed"] })
  .flag("limit", "number", "Most tickets to show.", { default: 20 })
  .handle(async (p, app) => {
    const r = await app.api.get<{ tickets: Ticket[] }>("api", `/v1/feedback/tickets${q({ status: p.flags.status as string, limit: p.flags.limit as number })}`);
    const { c } = app;
    app.print(r, () => table(r.tickets, [{ head: "", get: (t) => (t.unread ? c.brand("●") : " ") }, { head: "Ticket", get: (t) => c.muted(t.id) }, { head: "API", get: (t) => t.api_id ?? "" }, { head: "Kind", get: (t) => t.kind }, { head: "Status", get: (t) => (t.status === "answered" ? c.ok(t.status) : t.status === "open" ? c.warn(t.status) : c.muted(t.status)) }, { head: "Last", get: (t) => ago(t.last_message_at) }, { head: "Preview", get: (t) => t.preview.slice(0, 60) }], c));
  });

const thread = (app: App, t: Thread) =>
  [
    kv([["Ticket", t.ticket.id], ["API", t.ticket.api_id], ["Kind", t.ticket.kind], ["Status", t.ticket.status]], app.c),
    ...t.messages.map((m) => `\n${app.c.bold(m.author === "team" ? "Fnchain team" : m.author === "agent" ? "Your agent" : "You")} ${app.c.muted(time(m.created_at))}\n${m.body}${m.expected ? `\n${app.c.muted("Expected: ")}${m.expected}` : ""}`),
  ].join("\n");

export const feedbackShow = command<App>("feedback.show", "1.0.0")
  .summary("Read a ticket and its replies.")
  .arg("id", "Ticket id from fnchain feedback list.")
  .handle(async (p, app) => {
    const id = enc(p.args.id as string);
    const t = await app.api.get<Thread>("api", `/v1/feedback/tickets/${id}`);
    await app.api.send("api", `/v1/feedback/tickets/${id}/read`, "POST").catch(() => undefined);
    app.print(t, () => thread(app, t));
  });

export const feedbackReply = command<App>("feedback.reply", "1.0.0")
  .summary("Reply on a ticket. Never paste keys or secrets.")
  .arg("id", "Ticket id.")
  .arg("message", "Your reply.", { variadic: true })
  .writes()
  .handle(async (p, app) => {
    const body = (p.args.message as string[]).join(" ").trim();
    if (!body) throw usage("Write a reply.");
    const t = await app.api.send<Thread>("api", `/v1/feedback/tickets/${enc(p.args.id as string)}/messages`, "POST", { body });
    app.print(t, () => `${app.c.ok("✓")} Sent. The ticket is ${t.ticket.status}.`);
  });

export const feedbackClose = command<App>("feedback.close", "1.0.0")
  .summary("Close a ticket. A new reply opens it again.")
  .arg("id", "Ticket id.")
  .writes()
  .handle(async (p, app) => {
    const t = await app.api.send<Thread>("api", `/v1/feedback/tickets/${enc(p.args.id as string)}/status`, "POST", { status: "closed" });
    app.print(t, () => `${app.c.ok("✓")} Closed ${t.ticket.id}.`);
  });

const statusText = (app: App, a: Approval) => {
  const c = app.c;
  return a.status === "pending" ? c.warn("waiting") : a.status === "approved" || a.status === "used" ? c.ok(a.status) : a.status === "denied" ? c.bad(a.status) : c.muted(a.status);
};

export const approvalsList = command<App>("approvals.list", "1.0.0")
  .summary("Approval requests and what happened to them.")
  .handle(async (_p, app) => {
    const r = await app.api.get<{ approvals: Approval[] }>("auth", "/v1/approvals");
    app.print(r, () => table(r.approvals, [{ head: "ID", get: (a) => app.c.muted(a.id) }, { head: "Status", get: (a) => statusText(app, a) }, { head: "Change", get: (a) => a.summary }, { head: "Asked", get: (a) => ago(a.created_at) }], app.c));
  });

export const approvalsWait = command<App>("approvals.wait", "1.0.0")
  .summary("Wait until a request is approved or denied. Exit 0 when approved.")
  .arg("id", "Approval id.")
  .handle(async (p, app) => {
    const a = await waitFor(app, p.args.id as string);
    if (a.status !== "approved") throw explain(a);
    app.print({ approval: a }, () => `${app.c.ok("✓")} Approved. Run the command again with --approval ${a.id}.`, () => a.id);
  });

export const approvalsCancel = command<App>("approvals.cancel", "1.0.0")
  .summary("Cancel a request so it can no longer be used.")
  .arg("id", "Approval id.")
  .writes()
  .handle(async (p, app) => {
    const r = await app.api.send<{ approval: Approval }>("auth", `/v1/approvals/${enc(p.args.id as string)}`, "DELETE");
    app.print(r, () => `${app.c.ok("✓")} Cancelled ${r.approval.id}.`);
  });

export default [show, passkeys, removePasskey, feedbackList, feedbackShow, feedbackReply, feedbackClose, approvalsList, approvalsWait, approvalsCancel];
