// Sensitive changes from the CLI (ADR-036, console-api.md §3.2): file a request, let the person approve
// it on the website, then make the same call once with `Fnchain-Approval`. `--no-wait` prints the link
// and stops; the same command with `--approval <id>` finishes it later.
import type { App } from "./app";
import type { Parsed } from "./builder";
import { CliError, EXIT } from "./errors";
import { enc } from "./http";

export type Approval = {
  id: string;
  action: string;
  summary: string;
  payload: Record<string, unknown>;
  status: "pending" | "approved" | "denied" | "used" | "cancelled" | "expired";
  connection: { id: string; name: string | null };
  created_at: string;
  expires_at: string;
  decided_at: string | null;
  used_at: string | null;
  url: string;
};

export const HEADER = "Fnchain-Approval";
const POLL_MS = 2_000;

export const approvalError = (message: string, a: Approval | null, fix?: string) =>
  new CliError(message, {
    exit: EXIT.approval,
    code: "cli.approval",
    fix,
    body: { code: "cli.approval", message, ...(fix ? { fix } : {}), ...(a ? { approval: a } : {}) },
  });

/** The approval page, always on the website origin the CLI is configured for, never a link from the answer. */
export const pageUrl = (app: App, id: string) => new URL(`/app/approvals/${enc(id)}`, app.origins.web).toString();

/**
 * Wait until the request is no longer pending. Polls every 2 s, slows down when rate limited, and
 * stops a little after the request's own expiry even if the server has not marked it expired yet.
 */
export async function waitFor(app: App, id: string, expiresAt?: string): Promise<Approval> {
  const deadline = (expiresAt ? Date.parse(expiresAt) : app.now() + 10 * 60_000) + 30_000;
  let delay = POLL_MS;
  for (;;) {
    let approval: Approval | null = null;
    try {
      ({ approval } = await app.api.get<{ approval: Approval }>("auth", `/v1/approvals/${enc(id)}`));
      delay = POLL_MS;
    } catch (e) {
      if (!(e instanceof CliError) || (e.exit !== EXIT.rateLimited && e.code !== "cli.network")) throw e;
      delay = Math.min(delay * 2, 30_000);
    }
    if (approval && approval.status !== "pending") return approval;
    if (app.now() > deadline) {
      if (!approval) throw new CliError("The request could not be checked before it expired.", { code: "cli.network", fix: `See it with fnchain approvals list.` });
      return { ...approval, status: "expired" };
    }
    await app.sleep(delay);
  }
}

export function explain(a: Approval): CliError {
  switch (a.status) {
    case "denied":
      return approvalError("The request was denied on the website. Nothing changed.", a);
    case "expired":
      return approvalError("The request expired before it was approved. Nothing changed.", a, "Run the command again.");
    case "cancelled":
      return approvalError("The request was cancelled. Nothing changed.", a);
    case "used":
      return approvalError("This approval was already used.", a, "Run the command again for a new one.");
    default:
      return approvalError(`The request is ${a.status}.`, a);
  }
}

/**
 * Run `call` with an approval for exactly `action` and `payload`. A website-session token never gets
 * here: the CLI only holds CLI tokens, so every sensitive change goes through a request.
 */
export async function withApproval<T>(app: App, p: Parsed, action: string, payload: Record<string, unknown>, call: (headers: Record<string, string>) => Promise<T>): Promise<T> {
  const given = p.flags.approval as string | undefined;
  if (given) return call({ [HEADER]: given });

  const { approval } = await app.api.send<{ approval: Approval }>("auth", "/v1/approvals", "POST", { action, payload });
  const { c } = app;
  app.err(`${c.warn("●")} ${c.bold("Approval needed")}  ${approval.summary}`);
  const url = pageUrl(app, approval.id);
  app.err(`  Approve it on the website: ${c.link(url, url)}`);

  if (p.flags["no-wait"]) {
    throw approvalError("Waiting for approval on the website.", approval, `When it is approved, run the same command with --approval ${approval.id}.`);
  }
  if (app.interactive) app.open(url);
  app.err(c.muted("  Waiting… (Ctrl-C cancels the request)"));

  const off = app.onInterrupt(async () => {
    await app.api.send("auth", `/v1/approvals/${enc(approval.id)}`, "DELETE").catch(() => undefined);
  });
  try {
    const settled = await waitFor(app, approval.id, approval.expires_at);
    if (settled.status !== "approved") throw explain(settled);
    app.err(`${c.ok("✓")} Approved`);
    return await call({ [HEADER]: approval.id });
  } finally {
    off();
  }
}
