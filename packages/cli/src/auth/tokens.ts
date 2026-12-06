// The signed-in state: OAuth tokens in the OS credential store, refreshed before they expire.
// Refresh tokens rotate and a reused one revokes the whole connection, so two CLI processes must never
// refresh at once: a lock file next to nothing secret serializes them, and the loser re-reads the store.
import { closeSync, mkdirSync, openSync, rmSync, statSync } from "node:fs";
import { homedir, tmpdir } from "node:os";
import { join } from "node:path";
import { CliError, EXIT } from "../errors";
import type { CredentialStore } from "./keychain";

export type Tokens = {
  access: string;
  refresh: string;
  /** Unix ms. */
  expires_at: number;
  scopes: string[];
  /** When this sign-in happened, Unix ms. */
  signed_in_at: number;
};

const PREFIX = { access: "snapfzzo_", refresh: "snapfzzr_" };

export function encode(t: Tokens): string {
  return Buffer.from(JSON.stringify(t)).toString("base64url");
}

export function decode(raw: string): Tokens | null {
  try {
    const t = JSON.parse(Buffer.from(raw, "base64url").toString("utf8")) as Tokens;
    if (typeof t.access !== "string" || !t.access.startsWith(PREFIX.access)) return null;
    if (typeof t.refresh !== "string" || !t.refresh.startsWith(PREFIX.refresh)) return null;
    if (typeof t.expires_at !== "number" || !Array.isArray(t.scopes)) return null;
    return t;
  } catch {
    return null;
  }
}

export const notSignedIn = () =>
  new CliError("You are not signed in.", { exit: EXIT.unauthorized, code: "cli.not_signed_in", fix: "Run snapfzz auth login." });

/** A token from the environment wins over the store (for CI); it is never refreshed or saved. */
export function envToken(env: NodeJS.ProcessEnv = process.env): string | null {
  const t = env.SNAPFZZ_TOKEN;
  return t && t.startsWith(PREFIX.access) ? t : null;
}

export class TokenStore {
  constructor(
    readonly store: CredentialStore,
    readonly account: string,
    private readonly lockDir = join(process.env.XDG_RUNTIME_DIR || tmpdir(), `snapfzz-cli-${safeUser()}`),
  ) {}

  load(): Tokens | null {
    const raw = this.store.get(this.account);
    return raw ? decode(raw) : null;
  }
  save(t: Tokens): void {
    this.store.set(this.account, encode(t));
  }
  clear(): boolean {
    return this.store.delete(this.account);
  }

  /** Run `fn` holding the refresh lock. A lock older than 60 s is left by a crash and is taken over. */
  async locked<T>(fn: () => Promise<T>, waitMs = 15_000): Promise<T> {
    mkdirSync(this.lockDir, { recursive: true, mode: 0o700 });
    const path = join(this.lockDir, `${this.account.replace(/[^A-Za-z0-9.-]/g, "_")}.lock`);
    const start = Date.now();
    for (;;) {
      try {
        closeSync(openSync(path, "wx", 0o600));
        break;
      } catch {
        const age = (() => {
          try {
            return Date.now() - statSync(path).mtimeMs;
          } catch {
            return 0;
          }
        })();
        if (age > 60_000) rmSync(path, { force: true });
        else if (Date.now() - start > waitMs) throw new CliError("Another snapfzz process is refreshing the sign-in. Try again in a moment.");
        else await new Promise((r) => setTimeout(r, 100));
      }
    }
    try {
      return await fn();
    } finally {
      rmSync(path, { force: true });
    }
  }
}

function safeUser(): string {
  return homedir().split(/[\\/]/).filter(Boolean).at(-1)?.replace(/[^A-Za-z0-9_-]/g, "") || "user";
}

/** Refresh a minute early so a long command does not fail half way. */
export const needsRefresh = (t: Tokens, now = Date.now()) => t.expires_at - now < 60_000;
