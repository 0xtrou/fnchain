// `snapfzz auth login`: OAuth 2.1 authorization code with PKCE as the built-in client snapfzz-cli
// (ADR-036). Consent happens on the website, signed in, exactly as for any connected app. The answer
// comes back to a one-time server on 127.0.0.1; on a machine without a browser, paste the address the
// browser ended on instead.
import { spawn } from "node:child_process";
import { createHash, randomBytes } from "node:crypto";
import { type IncomingMessage, type ServerResponse, createServer } from "node:http";
import type { AddressInfo } from "node:net";
import { createInterface } from "node:readline";
import { CLIENT_ID, type Origins, SCOPES } from "../config";
import { CliError, EXIT } from "../errors";

export type Pkce = { verifier: string; challenge: string; state: string };

export function pkce(rand: (n: number) => Buffer = randomBytes): Pkce {
  const verifier = rand(32).toString("base64url");
  return { verifier, challenge: createHash("sha256").update(verifier).digest("base64url"), state: rand(16).toString("base64url") };
}

export function authorizeUrl(o: Origins, p: Pkce, redirectUri: string, scope = SCOPES, clientId = CLIENT_ID): string {
  const u = new URL("/oauth/authorize", o.web);
  for (const [k, v] of Object.entries({ client_id: clientId, redirect_uri: redirectUri, response_type: "code", scope, state: p.state, code_challenge: p.challenge, code_challenge_method: "S256" })) {
    u.searchParams.set(k, v);
  }
  return u.toString();
}

/** The code from the address the browser was sent back to. Checks `state`. */
export function codeFrom(address: string, state: string): string {
  let u: URL;
  try {
    u = new URL(address.trim());
  } catch {
    throw new CliError("That is not the address from the browser.", { exit: EXIT.invalidInput, code: "cli.usage" });
  }
  const err = u.searchParams.get("error");
  if (err === "access_denied") throw new CliError("Sign-in was declined on the website.", { exit: EXIT.unauthorized, code: "cli.access_denied" });
  if (err) throw new CliError(`Sign-in failed: ${err}.`, { exit: EXIT.unauthorized, code: "cli.oauth_error" });
  if (u.searchParams.get("state") !== state) throw new CliError("The sign-in answer does not belong to this login. Start again.", { exit: EXIT.unauthorized, code: "cli.state_mismatch" });
  const code = u.searchParams.get("code");
  if (!code) throw new CliError("The address has no sign-in code.", { exit: EXIT.invalidInput, code: "cli.usage" });
  return code;
}

const esc = (s: string) => s.replace(/[&<>"']/g, (ch) => `&#${ch.charCodeAt(0)};`);
const PAGE = (title: string, text: string) =>
  `<!doctype html><meta charset="utf-8"><meta name="referrer" content="no-referrer"><title>${esc(title)}</title><body style="font:16px system-ui;display:grid;place-items:center;height:90vh;color:#171717"><div style="text-align:center"><div style="font-size:40px;color:#ff9900">&#9889;</div><h1 style="font-size:22px">${esc(title)}</h1><p style="color:#737373">${esc(text)}</p></div>`;
const HTML = { "Content-Type": "text/html; charset=utf-8", "Cache-Control": "no-store", "Content-Security-Policy": "default-src 'none'; style-src 'unsafe-inline'" };

export type Loopback = { redirectUri: string; code: Promise<string>; close(): void };

/** A one-time server for the redirect, on a random port. */
export async function loopback(state: string, timeoutMs = 5 * 60_000): Promise<Loopback> {
  let settle!: (v: string) => void;
  let fail!: (e: Error) => void;
  const code = new Promise<string>((res, rej) => {
    settle = res;
    fail = rej;
  });
  const server = createServer((req: IncomingMessage, res: ServerResponse) => {
    const url = new URL(req.url ?? "/", "http://127.0.0.1");
    if (url.pathname !== "/callback") {
      res.writeHead(404).end();
      return;
    }
    // Any page in the browser can request this address. Only an answer carrying our `state` counts;
    // anything else is turned away and the login keeps waiting.
    if (url.searchParams.get("state") !== state) {
      res.writeHead(400, HTML).end(PAGE("Sign-in did not finish", "This answer does not belong to the login in your terminal."));
      return;
    }
    try {
      const c = codeFrom(url.toString(), state);
      res.writeHead(200, HTML).end(PAGE("Signed in", "You can close this tab and go back to the terminal."));
      settle(c);
    } catch (e) {
      res.writeHead(400, HTML).end(PAGE("Sign-in did not finish", (e as Error).message));
      fail(e as Error);
    }
  });
  await new Promise<void>((r, j) => {
    server.once("error", j);
    server.listen(0, "127.0.0.1", r);
  });
  const port = (server.address() as AddressInfo).port;
  const timer = setTimeout(() => fail(new CliError("Sign-in timed out after 5 minutes.", { exit: EXIT.unauthorized, code: "cli.timeout" })), timeoutMs);
  const close = () => {
    clearTimeout(timer);
    server.close();
  };
  code.then(close, close);
  return { redirectUri: `http://127.0.0.1:${port}/callback`, code, close };
}

/** Wait for a pasted address on stdin, for machines whose browser cannot reach this one. */
export function pasted(state: string, input: NodeJS.ReadableStream = process.stdin): { code: Promise<string>; stop(): void } {
  if (!(input as NodeJS.ReadStream).isTTY) return { code: new Promise(() => {}), stop: () => {} };
  const rl = createInterface({ input });
  const code = new Promise<string>((res, rej) => {
    rl.on("line", (line: string) => {
      if (!line.trim()) return;
      try {
        res(codeFrom(line, state));
      } catch (e) {
        rej(e);
      }
    });
  });
  return { code, stop: () => rl.close() };
}

/** Open a URL in the default browser. Returns false when there is none to open. */
export function openBrowser(url: string, platform: NodeJS.Platform = process.platform): boolean {
  if (process.env.SNAPFZZ_NO_BROWSER || (platform === "linux" && !process.env.DISPLAY && !process.env.WAYLAND_DISPLAY)) return false;
  const [cmd, args] = platform === "darwin" ? ["open", [url]] : platform === "win32" ? ["rundll32", ["url.dll,FileProtocolHandler", url]] : ["xdg-open", [url]];
  try {
    const child = spawn(cmd, args as string[], { stdio: "ignore", detached: true, windowsHide: true });
    child.on("error", () => {});
    child.unref();
    return true;
  } catch {
    return false;
  }
}
