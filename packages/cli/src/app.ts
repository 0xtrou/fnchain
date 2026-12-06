// What every command gets: the API client, colours, origins and printing. Built once per run in
// bin.ts; tests build it with fakes.
import type { Context } from "./builder";
import type { CredentialStore } from "./auth/keychain";
import type { TokenStore } from "./auth/tokens";
import type { Origins } from "./config";
import type { Api } from "./http";
import type { Paint } from "./tui/color";

export interface App extends Context {
  readonly api: Api;
  readonly c: Paint;
  readonly origins: Origins;
  readonly tokens: TokenStore | null;
  /** The credential store, or the reason there is none on this machine. */
  readonly store: CredentialStore | Error;
  readonly interactive: boolean;
  /** The environment of this run (process.env, or the one a test or embedder gave). */
  readonly env: NodeJS.ProcessEnv;
  /** `--json`: the data as JSON. Otherwise the text, unless `--quiet` gives a short form. */
  print(data: unknown, text: () => string, quiet?: () => string): void;
  open(url: string): boolean;
  sleep(ms: number): Promise<void>;
  now(): number;
  /** Ctrl-C handlers, run before exit. */
  onInterrupt(fn: () => Promise<void>): () => void;
  /** Write to stdout as is, without a newline (streamed output). */
  write(chunk: string | Uint8Array): void;
  /** Standard input, for `--file -` and `--batch -`. */
  readonly stdin: NodeJS.ReadableStream;
}

export function printer(json: boolean, quiet: boolean, out: (s: string) => void): App["print"] {
  return (data, text, short) => {
    if (json) out(JSON.stringify(data, null, 2));
    else if (quiet && short) out(short());
    else out(text());
  };
}
