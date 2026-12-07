// auth login | logout | status. Sign-in is OAuth with consent on the website (ADR-036): a one-time code by
// default (device grant, ADR-038), or a redirect to 127.0.0.1 with --loopback. The tokens go
// to the OS credential store. `status` shows who is signed in, how, until when, and the plan.
import type { App } from "../app";
import { deviceSignIn } from "../auth/device";
import { KeychainError } from "../auth/keychain";
import { type Pkce, authorizeUrl, loopback, pasted, pkce } from "../auth/oauth";
import { envToken, notSignedIn } from "../auth/tokens";
import { command } from "../builder";
import { CLIENT_ID } from "../config";
import { CliError, EXIT } from "../errors";
import { tokensFrom, type TokenReply } from "../http";
import { ago, until } from "../output";
import { badge, panel } from "../tui/panel";
import { VERSION } from "../version";

type Me = { account: { id: string; email: string; name: string | null; created_at: string }; auth: { via: string; connection_id?: string; scopes?: string[]; expires_at?: string } };
type Billing = { subscription: { plan_id: string; billing: string; status: string; period_end: string; cancel_at_period_end: boolean } | null; balance: { total: string } };

const NO_STORE_FIX =
  "Start a keyring (GNOME Keyring or KWallet on Linux) and sign in again. Without one, use an API key: set SNAPFZZ_API_KEY (create one at https://platform.snapfzz.com/app/keys).";

function storeOrFail(app: App) {
  if (app.store instanceof Error) {
    throw new CliError(app.store.message, { exit: EXIT.unauthorized, code: "cli.no_credential_store", fix: NO_STORE_FIX });
  }
  if (!app.tokens) throw notSignedIn();
  return app.tokens;
}

/** Read the store once, so a store that cannot work fails before a code is shown. */
function probeStore(app: App) {
  const tokens = storeOrFail(app);
  try {
    tokens.load(true);
  } catch (e) {
    if (e instanceof KeychainError) throw new CliError(`No credential store: ${e.message}`, { exit: EXIT.unauthorized, code: "cli.no_credential_store", fix: NO_STORE_FIX });
    throw e;
  }
}

/** The redirect flow: the website sends the answer to a one-time server on 127.0.0.1. */
async function loopbackSignIn(app: App, p: Pkce, browser: boolean): Promise<TokenReply> {
  const lb = await loopback(p.state);
  const url = authorizeUrl(app.origins, p, lb.redirectUri);
  const { c } = app;
  const opened = browser && app.open(url);
  app.err(opened ? `Opening your browser to sign in…` : `Open this link in a browser to sign in:`);
  app.err(`  ${c.link(url, url)}`);
  app.err(c.muted(`  Approve "Snapfzz CLI" on the website. If the browser is on another machine, paste the address it ends on here.`));
  const paste = pasted(p.state);
  try {
    const code = await Promise.race([lb.code, paste.code]);
    const tok = await app.api.call<TokenReply>("auth", "/oauth/token", {
      auth: "none",
      form: { grant_type: "authorization_code", code, redirect_uri: lb.redirectUri, client_id: CLIENT_ID, code_verifier: p.verifier },
    });
    return tok.data;
  } finally {
    lb.close();
    paste.stop();
  }
}

/** Keep the new sign-in. A second login replaces the first: the old connection is ended so it does not linger on the website. */
async function keep(app: App, reply: TokenReply): Promise<string> {
  const tokens = tokensFrom(reply);
  const store = storeOrFail(app);
  const previous = (() => {
    try {
      return store.load(true);
    } catch {
      return null;
    }
  })();
  store.save(tokens);
  if (previous && previous.refresh !== tokens.refresh) await revoke(app, previous.refresh);
  return tokens.access;
}

async function revoke(app: App, refresh: string): Promise<boolean> {
  try {
    await app.api.call("auth", "/oauth/revoke", { auth: "none", form: { token: refresh, client_id: CLIENT_ID } });
    return true;
  } catch {
    return false;
  }
}

export const login = command<App>("auth.login", "1.1.1")
  .summary("Sign in with a one-time code entered on the website, and keep the sign-in in your OS credential store.")
  .flag("no-browser", "boolean", "Print the link instead of opening a browser.")
  .flag("loopback", "boolean", "Sign in with a redirect to this machine instead of a code.")
  .example("snapfzz auth login")
  .example("snapfzz auth login --no-browser")
  .writes()
  .handle(async (p, app) => {
    probeStore(app);
    const browser = !p.flags["no-browser"];
    await keep(app, p.flags.loopback ? await loopbackSignIn(app, pkce(), browser) : await deviceSignIn(app, browser));
    const me = await app.api.get<Me>("auth", "/v1/me");
    app.print({ signed_in: true, account: me.account, auth: me.auth }, () => `${app.c.ok("✓")} Signed in as ${app.c.bold(me.account.email)}.`, () => me.account.email);
  });

export const logout = command<App>("auth.logout", "1.0.0")
  .summary("Sign out: revoke the CLI's tokens and remove them from this machine.")
  .writes()
  .handle(async (_p, app) => {
    const tokens = storeOrFail(app);
    const t = tokens.load();
    // Revoking the refresh token ends the whole CLI connection on the server.
    const revoked = t ? await revoke(app, t.refresh) : false;
    const removed = tokens.clear();
    const { c } = app;
    app.print({ signed_out: true, removed, revoked }, () => {
      if (!t) return "You were not signed in.";
      if (revoked) return `${c.ok("✓")} Signed out.`;
      const web = new URL("/app/connections", app.origins.web);
      return `${c.ok("✓")} Removed the sign-in from this machine.\n${c.warn("●")} The server could not be reached, so the connection is still active. Disconnect "Snapfzz CLI" at ${c.link(web.toString(), web.toString())}.`;
    });
  });

export const status = command<App>("auth.status", "1.0.0")
  .summary("Show who is signed in, how, until when, and the plan.")
  .handle(async (_p, app) => {
    const { c } = app;
    let storeName = app.store instanceof Error ? null : app.store.name;
    const fromEnv = envToken(app.env);
    let saved: ReturnType<NonNullable<App["tokens"]>["load"]> = null;
    try {
      saved = app.tokens?.load() ?? null;
    } catch {
      // The store could not be read (no keyring running): report it in the panel instead of failing.
      storeName = null;
    }
    if (!fromEnv && !saved) {
      if (app.json) throw new CliError("You are not signed in.", { exit: EXIT.unauthorized, code: "cli.not_signed_in", fix: "Run snapfzz auth login." });
      app.print(
        { signed_in: false, credential_store: storeName },
        () => panel({ title: "CLI", subtitle: `${VERSION}`, facts: [{ label: "Signed in", value: badge(c, "muted", "no") }, { label: "Credential store", value: storeName ?? c.warn("not available") }], footer: [`Sign in with ${c.bold("snapfzz auth login")}.`, ...(storeName ? [] : [c.muted("No keyring is running here: start one (GNOME Keyring, KWallet) or set SNAPFZZ_TOKEN.")])] }, c.depth),
      );
      throw new CliError("You are not signed in.", { exit: EXIT.unauthorized, code: "cli.not_signed_in", fix: "Run snapfzz auth login.", shown: true });
    }
    const [me, billing] = await Promise.all([app.api.get<Me>("auth", "/v1/me"), app.api.get<Billing>("billing", "/v1/billing").catch(() => null)]);
    const sub = billing?.subscription ?? null;
    const scopes = me.auth.scopes ?? saved?.scopes ?? [];
    const data = {
      signed_in: true,
      account: me.account,
      auth: { ...me.auth, source: fromEnv ? "SNAPFZZ_TOKEN" : "credential_store", credential_store: fromEnv ? null : storeName, signed_in_at: saved ? new Date(saved.signed_in_at).toISOString() : null },
      plan: sub ? { id: sub.plan_id, billing: sub.billing, status: sub.status, renews: !sub.cancel_at_period_end, period_end: sub.period_end } : null,
      credits: billing?.balance.total ?? null,
      origins: app.origins,
    };
    const expires = me.auth.expires_at ? Date.parse(me.auth.expires_at) : saved?.expires_at;
    const plan = sub ? `${sub.plan_id.toUpperCase()} · ${sub.billing === "year" ? "yearly" : "monthly"}${sub.cancel_at_period_end ? c.warn(" · ends ") + sub.period_end.slice(0, 10) : ""}` : c.muted("no plan");
    app.print(
      data,
      () =>
        panel(
          {
            title: "CLI",
            subtitle: `${VERSION} · ${new URL(app.origins.auth).host}`,
            facts: [
              { label: "Signed in", value: badge(c, "ok", c.bold(me.account.email)) },
              ...(me.account.name ? [{ label: "Name", value: me.account.name }] : []),
              { label: "Account", value: c.muted(me.account.id) },
              { gap: true },
              { section: "Session" },
              { label: "Via", value: fromEnv ? "SNAPFZZ_TOKEN" : `${storeName}` },
              { label: "Connection", value: me.auth.connection_id ? c.muted(me.auth.connection_id) : c.muted("none") },
              { label: "Scopes", value: scopes.join(" ") || c.muted("none") },
              { label: "Token", value: expires ? `refreshes ${until(expires)}` : c.muted("unknown") },
              ...(saved ? [{ label: "Since", value: ago(new Date(saved.signed_in_at).toISOString()) }] : []),
              { gap: true },
              { section: "Billing" },
              { label: "Plan", value: plan },
              { label: "Credits", value: billing ? c.bold(billing.balance.total) : c.muted("unavailable") },
            ],
            footer: [c.muted(`Sensitive changes ask for your approval on ${new URL(app.origins.web).host}.`)],
          },
          c.depth,
        ),
      () => me.account.email,
    );
  });

export default [login, logout, status];
