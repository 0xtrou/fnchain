// keys list | create | roll | revoke. Creating, rolling and revoking need an approval on the website.
import type { App } from "../app";
import { withApproval } from "../approvals";
import { command } from "../builder";
import { enc } from "../http";
import { ago, day, table } from "../output";

type Key = { id: string; name: string; prefix: string; mode: "live" | "test"; created_at: string; last_used_at: string | null; revoked_at: string | null };

function secretBlock(app: App, key: Key, secret: string): string {
  const { c } = app;
  return [
    `${c.ok("✓")} ${c.bold(key.name)} ${c.muted(`(${key.mode}, ${key.id})`)}`,
    "",
    `  ${c.bold(secret)}`,
    "",
    c.warn("  Shown once. Store it in your secret manager now; Snapfzz keeps only a hash."),
  ].join("\n");
}

export const list = command<App>("keys.list", "1.0.0")
  .summary("List API keys.")
  .flag("all", "boolean", "Include revoked keys.")
  .handle(async (p, app) => {
    const { keys } = await app.api.get<{ keys: Key[] }>("auth", "/v1/keys");
    const shown = p.flags.all ? keys : keys.filter((k) => !k.revoked_at);
    const { c } = app;
    app.print(
      { keys: shown },
      () => table(shown, [{ head: "ID", get: (k) => c.muted(k.id) }, { head: "Name", get: (k) => c.bold(k.name) }, { head: "Mode", get: (k) => (k.mode === "live" ? c.brand("live") : c.info("test")) }, { head: "Key", get: (k) => `${k.prefix}…` }, { head: "Created", get: (k) => day(k.created_at) }, { head: "Last used", get: (k) => (k.revoked_at ? c.bad(`revoked ${day(k.revoked_at)}`) : ago(k.last_used_at)) }], c),
      () => shown.map((k) => k.id).join("\n"),
    );
  });

export const create = command<App>("keys.create", "1.0.0")
  .summary("Create an API key. Needs your approval on the website.")
  .arg("name", "A name you will recognise, like 'prod bot'.")
  .flag("mode", "string", "live spends credits; test answers from test credits.", { values: ["live", "test"], default: "test" })
  .needsApproval()
  .example("snapfzz keys create 'prod bot' --mode live")
  .handle(async (p, app) => {
    const payload = { name: (p.args.name as string).trim(), mode: p.flags.mode as string };
    const r = await withApproval(app, p, "keys.create", payload, (headers) => app.api.send<{ key: Key; secret: string }>("auth", "/v1/keys", "POST", payload, headers));
    app.print(r, () => secretBlock(app, r.key, r.secret), () => r.secret);
  });

export const roll = command<App>("keys.roll", "1.0.0")
  .summary("Replace a key's secret. The old secret stops working at once. Needs approval.")
  .arg("id", "Key id from snapfzz keys list.")
  .needsApproval()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const r = await withApproval(app, p, "keys.roll", { id }, (headers) => app.api.send<{ key: Key; secret: string }>("auth", `/v1/keys/${enc(id)}/roll`, "POST", undefined, headers));
    app.print(r, () => secretBlock(app, r.key, r.secret), () => r.secret);
  });

export const revoke = command<App>("keys.revoke", "1.0.0")
  .summary("Revoke a key. Calls with it stop working at once. Needs approval.")
  .arg("id", "Key id from snapfzz keys list.")
  .needsApproval()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const r = await withApproval(app, p, "keys.revoke", { id }, (headers) => app.api.send<{ key: Key }>("auth", `/v1/keys/${enc(id)}`, "DELETE", undefined, headers));
    app.print(r, () => `${app.c.ok("✓")} Revoked ${app.c.bold(r.key.name)} ${app.c.muted(r.key.id)}`, () => r.key.id);
  });

export default [list, create, roll, revoke];
