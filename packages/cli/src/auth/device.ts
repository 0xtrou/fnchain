// `fnchain auth login` by default: the device authorization grant (RFC 8628, ADR-038), as `gh auth login`
// does it. The CLI shows a short code, the person enters it on the website while signed in, and the CLI
// polls the token endpoint until the person allows or denies it. Nothing listens on this machine, so it
// works over SSH and in containers.
import type { App } from "../app";
import { CLIENT_ID, SCOPES } from "../config";
import { CliError, EXIT } from "../errors";
import type { TokenReply } from "../http";

export const DEVICE_GRANT = "urn:ietf:params:oauth:grant-type:device_code";

export type DeviceStart = {
  device_code: string;
  user_code: string;
  verification_uri: string;
  verification_uri_complete?: string;
  expires_in: number;
  interval: number;
};

const expired = () =>
  new CliError("The code expired before it was entered. Run `fnchain auth login` again.", { exit: EXIT.unauthorized, code: "cli.device_expired" });

/** Ask for a code pair, show it, and wait for the answer from the website. */
export async function deviceSignIn(app: App, browser: boolean): Promise<TokenReply> {
  const start = (await app.api.call<DeviceStart>("auth", "/oauth/device_authorization", { auth: "none", form: { client_id: CLIENT_ID, scope: SCOPES } })).data;
  const { c } = app;
  const page = start.verification_uri_complete ?? start.verification_uri;
  app.err(`${c.warn("!")} Your one-time code: ${c.bold(start.user_code)}`);
  const opened = browser && app.interactive && app.open(page);
  app.err(opened ? `Opening ${c.link(start.verification_uri, start.verification_uri)} in your browser…` : `Open ${c.link(start.verification_uri, start.verification_uri)} on any device and enter the code.`);
  app.err(c.muted(`  Check that the website shows the same code, then allow "Fnchain CLI". Waiting…`));
  return poll(app, start);
}

/** Poll until allowed, denied or expired. `slow_down` adds 5 seconds, as RFC 8628 §3.5 asks. */
export async function poll(app: App, start: DeviceStart): Promise<TokenReply> {
  let interval = Math.max(1, start.interval);
  const deadline = app.now() + start.expires_in * 1000;
  while (app.now() < deadline) {
    await app.sleep(interval * 1000);
    try {
      return (await app.api.call<TokenReply>("auth", "/oauth/token", { auth: "none", form: { grant_type: DEVICE_GRANT, device_code: start.device_code, client_id: CLIENT_ID } })).data;
    } catch (e) {
      if (!(e instanceof CliError)) throw e;
      switch (e.code) {
        case "identity.oauth_authorization_pending":
          continue;
        case "identity.oauth_slow_down":
          interval += 5;
          continue;
        case "identity.oauth_access_denied":
          throw new CliError("Sign-in was declined on the website.", { exit: EXIT.unauthorized, code: "cli.access_denied" });
        case "identity.oauth_expired_token":
          throw expired();
        default:
          throw e;
      }
    }
  }
  throw expired();
}
