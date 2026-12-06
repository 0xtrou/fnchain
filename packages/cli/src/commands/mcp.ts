// mcp list | request | limit | remove. MCP connections are OAuth grants on the account (console-api.md
// §3.1). The CLI shows and manages them through the console; it never writes another agent's config or
// touches its runtime (ADR-036). `request` opens the same website consent an agent would.
import type { App } from "../app";
import { withApproval } from "../approvals";
import { command } from "../builder";
import { CliError, EXIT, usage } from "../errors";
import { enc } from "../http";
import { ago, day, table, usd } from "../output";

type Connection = { id: string; client_id: string; client_name: string; scopes: string[]; daily_limit_usd_cents: number | null; spent_today_usd_cents: number; created_at: string; last_used_at: string | null; revoked_at: string | null };

const CLI_CLIENT = "snapfzz-cli";

export const list = command<App>("mcp.list", "1.0.0")
  .summary("List apps connected over MCP or OAuth, with today's spend and limit.")
  .flag("all", "boolean", "Include disconnected apps.")
  .handle(async (p, app) => {
    const { connections } = await app.api.get<{ connections: Connection[] }>("auth", "/v1/connections");
    const shown = connections.filter((x) => (p.flags.all || !x.revoked_at));
    const { c } = app;
    app.print(
      { connections: shown },
      () =>
        table(shown, [
          { head: "ID", get: (x) => c.muted(x.id) },
          { head: "App", get: (x) => c.bold(x.client_name) + (x.client_id === CLI_CLIENT ? c.muted(" (this CLI)") : "") },
          { head: "Scopes", get: (x) => x.scopes.join(" ") },
          { head: "Today", get: (x) => `${usd(x.spent_today_usd_cents)}${x.daily_limit_usd_cents === null ? c.muted(" / no limit") : ` / ${usd(x.daily_limit_usd_cents)}`}`, align: "right" },
          { head: "Last used", get: (x) => (x.revoked_at ? c.bad(`disconnected ${day(x.revoked_at)}`) : ago(x.last_used_at)) },
        ], c),
      () => shown.map((x) => x.id).join("\n"),
    );
  });

export const request = command<App>("mcp.request", "1.0.0")
  .summary("Print the MCP server URL and how an agent connects; consent always happens on the website.")
  .arg("agent", "The agent's name, shown in the steps (for example claude, codex, cursor).", { required: false })
  .handle(async (p, app) => {
    const agent = (p.args.agent as string | undefined) ?? "your agent";
    const { c } = app;
    const steps = [
      `Add this MCP server in ${agent}'s settings: ${app.origins.mcp}`,
      `${agent} opens ${new URL(app.origins.web).host} to sign in; approve it there and choose a daily limit.`,
      "It then appears in snapfzz mcp list.",
    ];
    app.print(
      { server_url: app.origins.mcp, docs: new URL("/docs/mcp", app.origins.site).toString(), steps },
      () => [c.bold(`Connect ${agent} to Snapfzz`), "", ...steps.map((s, i) => `  ${c.brand(String(i + 1))}  ${s}`), "", c.muted(`Setup for each agent: ${new URL("/docs/mcp", app.origins.site)}`)].join("\n"),
      () => app.origins.mcp,
    );
  });

function cents(raw: string): number | null {
  if (raw === "none" || raw === "off") return null;
  const t = raw.replace(/^\$/, "");
  if (!/^\d+(\.\d{1,2})?$/.test(t)) throw usage("The limit is dollars like 5 or 12.50, or none.");
  const [w, f = ""] = t.split(".");
  return Number(w) * 100 + Number(f.padEnd(2, "0"));
}

export const limit = command<App>("mcp.limit", "1.0.0")
  .summary("Set a connection's daily spend limit in dollars, or none. Needs approval.")
  .arg("id", "Connection id from snapfzz mcp list.")
  .arg("dollars", "Daily limit like 5 or 12.50, or none.")
  .needsApproval()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const value = cents(p.args.dollars as string);
    if (value === 0) throw new CliError("A limit of $0 stops the app. Use snapfzz mcp remove to disconnect it.", { exit: EXIT.invalidInput, code: "cli.usage" });
    const payload = { id, daily_limit_usd_cents: value };
    const r = await withApproval(app, p, "connections.update", payload, (headers) => app.api.send<{ connection: Connection }>("auth", `/v1/connections/${enc(id)}`, "PATCH", { daily_limit_usd_cents: value }, headers));
    app.print(r, () => `${app.c.ok("✓")} ${r.connection.client_name}: ${value === null ? "no daily limit" : `${usd(value)} a day`}`);
  });

export const remove = command<App>("mcp.remove", "1.0.0")
  .summary("Disconnect an app. Its tokens stop working at once. Needs approval.")
  .arg("id", "Connection id from snapfzz mcp list.")
  .needsApproval()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const r = await withApproval(app, p, "connections.revoke", { id }, (headers) => app.api.send<{ connection: Connection }>("auth", `/v1/connections/${enc(id)}`, "DELETE", undefined, headers));
    app.print(r, () => `${app.c.ok("✓")} Disconnected ${app.c.bold(r.connection.client_name)}.`);
  });

export default [list, request, limit, remove];
