// mcp list | request | limit | remove. MCP connections are OAuth grants on the account (console-api.md
// §3.1). The CLI shows and manages them through the console; it never writes another agent's config or
// touches its runtime (ADR-036). `request` opens the same website consent an agent would.
import type { App } from "../app";
import { withApproval } from "../approvals";
import { command } from "../builder";
import { CliError, EXIT, usage } from "../errors";
import { enc } from "../http";
import { CLIENTS, findClient, setup } from "../mcp-clients";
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

export const request = command<App>("mcp.request", "1.1.0")
  .summary("Print how to add the Snapfzz MCP server to an agent: the exact command or config for each client. Consent always happens on the website.")
  .arg("agent", `The client: ${CLIENTS.map((x) => x.id).join(", ")}. Leave out to list them all.`, { required: false })
  .flag("with-key", "boolean", "Use the API key in SNAPFZZ_API_KEY instead of a browser sign-in (CI and servers).")
  .example("snapfzz mcp request claude-code")
  .example("snapfzz mcp request codex --with-key --json")
  .handle(async (p, app) => {
    const url = app.origins.mcp;
    const docs = new URL("/docs/mcp", app.origins.site).toString();
    const withKey = Boolean(p.flags["with-key"]);
    const name = p.args.agent as string | undefined;
    const { c } = app;
    const show = (s: ReturnType<typeof setup>) =>
      [
        c.bold(s.name),
        ...(s.command ? [`  ${s.command}`] : []),
        ...(s.config_file ? [`  ${c.muted(`In ${s.config_file}:`)}`, `  ${JSON.stringify(s.config)}`] : []),
        ...(s.header ? [`  ${c.muted(`Header: ${s.header}`)}`] : []),
        `  ${c.muted(s.then)}`,
      ].join("\n");
    if (name) {
      const client = findClient(name);
      if (!client) throw usage(`No setup for "${name}".`, `Use one of: ${CLIENTS.map((x) => x.id).join(", ")}. Any other client: add a remote MCP server (streamable HTTP) with ${url}.`);
      const s = setup(client, url, withKey);
      const steps = [`${client.name} lists snapfzz; the first call opens ${new URL(app.origins.web).host} to approve it and set a daily limit.`, "It then appears in snapfzz mcp list."];
      app.print(
        { server_url: url, transport: "streamable-http", docs, ...s, steps: withKey ? [] : steps },
        () => [show(s), "", ...(withKey ? [] : steps.map((x, i) => `  ${c.brand(String(i + 1))}  ${x}`)), c.muted(`Server ${url} · ${docs}`)].join("\n"),
        () => s.command ?? url,
      );
      return;
    }
    const all = CLIENTS.map((x) => setup(x, url, withKey));
    app.print(
      { server_url: url, transport: "streamable-http", docs, clients: all },
      () => [c.bold(`Snapfzz MCP server: ${url}`), c.muted("Streamable HTTP. Sign-in is OAuth in the browser; --with-key prints the API-key form."), "", ...all.map(show), "", c.muted(`Any other client: add a remote MCP server with the URL above. ${docs}`)].join("\n"),
      () => url,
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
