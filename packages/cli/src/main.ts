// Run one command line. Everything the outside world provides comes in `Deps`, so tests run the real
// commands against a fake server and a fake credential store.
import type { App } from "./app";
import { printer } from "./app";
import { type CredentialStore, KeychainError, osStore } from "./auth/keychain";
import { TokenStore, envToken } from "./auth/tokens";
import { openBrowser } from "./auth/oauth";
import { parse } from "./builder";
import { type DocCache, diskCache, noCache } from "./cache";
import { cacheDir, lockDir } from "./paths";
import { join } from "node:path";
import { type Origins, foreign, origins as readOrigins, profile } from "./config";
import { CliError, EXIT, usage } from "./errors";
import { Api, type Fetch } from "./http";
import { commandHelp, group, overview, suggest } from "./help";
import { registry } from "./registry";
import { colorDepth, paint } from "./tui/color";
import { badge, panel } from "./tui/panel";
import { VERSION } from "./version";

export type Deps = {
  env: NodeJS.ProcessEnv;
  out(s: string): void;
  err(s: string): void;
  isTTY: boolean;
  fetch?: Fetch;
  store?: () => CredentialStore;
  open?: (url: string) => boolean;
  sleep?: (ms: number) => Promise<void>;
  onSignal?: (fn: () => void) => () => void;
  cache?: DocCache;
  write?: (chunk: string | Uint8Array) => void;
  stdin?: NodeJS.ReadableStream;
};

const QUICK: [string, string][] = [
  ["fnchain auth login", "sign in through the website"],
  ["fnchain search swap quote", "find an API"],
  ["fnchain describe evm.amm.quote", "see its input and price"],
  ["fnchain call <api> --data '{…}'", "call it"],
  ["fnchain keys list", "manage API keys"],
  ["fnchain --help", "every command"],
];

function welcome(app: App, signedIn: boolean, storeName: string | null): string {
  const { c } = app;
  return panel(
    {
      title: "CLI",
      subtitle: `${VERSION} · functional crypto APIs from your terminal`,
      facts: [
        { label: "Signed in", value: signedIn ? badge(c, "ok", "yes · fnchain auth status") : badge(c, "muted", "no · fnchain auth login") },
        { label: "Credentials", value: storeName ?? c.warn("no credential store") },
        { label: "Server", value: new URL(app.origins.api).host },
        { gap: true },
        { section: "Start here" },
        ...QUICK.map(([cmd, what]) => ({ label: cmd, value: c.muted(what) })),
      ],
      footer: [c.muted(`Docs ${new URL("/docs/cli", app.origins.site)}`)],
    },
    c.depth,
  );
}

export async function run(argv: string[], d: Deps): Promise<number> {
  const json = argv.includes("--json");
  const quiet = argv.includes("--quiet") || argv.includes("-q");
  const noColor = argv.includes("--no-color") || json;
  const c = paint(noColor ? 0 : colorDepth(d.env, d.isTTY));
  let origins: Origins;
  try {
    origins = readOrigins(d.env);
  } catch (e) {
    d.err(`fnchain: ${(e as Error).message}`);
    return EXIT.invalidInput;
  }
  for (const f of foreign(origins, d.env)) d.err(`fnchain: ${f.name} points at ${f.host}; your sign-in is sent there.`);
  let store: CredentialStore | Error;
  try {
    store = (d.store ?? (() => osStore()))();
  } catch (e) {
    store = e as Error;
  }
  const tokens = store instanceof Error ? null : new TokenStore(store, profile(origins), lockDir(d.env));
  const handlers = new Set<() => Promise<void>>();
  const sleep = d.sleep ?? ((ms: number) => new Promise<void>((r) => setTimeout(r, ms)));
  const cache = d.env.FNCHAIN_NO_CACHE ? noCache : (d.cache ?? diskCache(join(cacheDir(d.env), "docs")));
  const app: App = {
    json,
    quiet,
    c,
    origins,
    tokens,
    store,
    interactive: d.isTTY && !json,
    env: d.env,
    api: new Api(origins, tokens, d.fetch, d.env, cache, sleep),
    out: d.out,
    err: (s) => {
      if (!quiet || s.startsWith("fnchain:")) d.err(s);
    },
    print: printer(json, quiet, d.out),
    open: (url) => (d.open ?? openBrowser)(url),
    sleep,
    write: d.write ?? ((chunk) => d.out(typeof chunk === "string" ? chunk : Buffer.from(chunk).toString("utf8"))),
    stdin: d.stdin ?? process.stdin,
    now: () => Date.now(),
    onInterrupt: (fn) => {
      handlers.add(fn);
      return () => handlers.delete(fn);
    },
  };
  const offSignal = d.onSignal?.(() => {
    void Promise.allSettled([...handlers].map((h) => h())).then(() => process.exit(130));
  });

  const reg = registry();
  const positional = leadingWords(argv);
  const wantsHelp = argv.includes("--help") || argv.includes("-h");
  try {
    if (argv[0] === "--version" || argv[0] === "-v" || argv[0] === "version") {
      app.print({ version: VERSION, node: process.versions.node, platform: `${process.platform}-${process.arch}` }, () => (d.isTTY ? `${c.brand("⚡")} ${c.bold("fnchain")} ${VERSION} ${c.muted(`node ${process.versions.node} · ${process.platform}-${process.arch}`)}` : VERSION), () => VERSION);
      return EXIT.ok;
    }
    if (positional.length === 0 && !wantsHelp) {
      let storeName = store instanceof Error ? null : store.name;
      let saved: ReturnType<TokenStore["load"]> = null;
      try {
        saved = tokens?.load() ?? null;
      } catch {
        storeName = null;
      }
      const signedIn = Boolean(envToken(d.env) || saved);
      app.print({ version: VERSION, signed_in: signedIn, credential_store: storeName, origins }, () => welcome(app, signedIn, storeName));
      return EXIT.ok;
    }
    if (argv[0] === "help" || (positional.length === 0 && wantsHelp)) {
      const sub = argv[0] === "help" ? argv.slice(1).filter((w) => !w.startsWith("-")) : [];
      const found = sub.length ? reg.find(sub) : null;
      d.out(found && found.rest.length === 0 ? commandHelp(found.cmd, c, reg.children(found.cmd.path)) : (sub.length && group(reg, sub[0]!, c)) || overview(reg, c));
      return EXIT.ok;
    }
    const found = reg.find(positional);
    if (!found || (found.rest.length > 0 && found.cmd.args.length === 0 && reg.children(found.cmd.path).length > 0)) {
      const g = positional[0] ? group(reg, positional[0], c) : null;
      if (g && (positional.length === 1 || wantsHelp)) {
        d.out(g);
        return EXIT.ok;
      }
      const hint = suggest(reg, positional);
      throw usage(`Unknown command "${positional.join(" ")}".`, hint ? `Did you mean fnchain ${hint}?` : "Run fnchain --help.");
    }
    const rest = argv.slice(found.cmd.path.length);
    const parsed = parse(found.cmd, rest);
    if (parsed.flags.help) {
      d.out(commandHelp(found.cmd, c, reg.children(found.cmd.path)));
      return EXIT.ok;
    }
    await found.cmd.run(parsed, app);
    return EXIT.ok;
  } catch (e) {
    return report(e, app, d);
  } finally {
    offSignal?.();
  }
}

/** Command words come first; the first flag or argument ends them. */
function leadingWords(argv: string[]): string[] {
  const out: string[] = [];
  for (const w of argv) {
    if (w.startsWith("-")) break;
    out.push(w);
  }
  return out;
}

function report(e: unknown, app: App, d: Deps): number {
  const err =
    e instanceof CliError
      ? e
      : e instanceof KeychainError
        ? new CliError(`No credential store: ${e.message}`, { exit: EXIT.unauthorized, code: "cli.credential_store", fix: "Set FNCHAIN_API_KEY for fnchain call and jobs, or FNCHAIN_TOKEN for account commands." })
        : new CliError(e instanceof Error ? e.message : String(e), { code: "cli.internal", fix: "If it keeps happening, run with FNCHAIN_DEBUG=1 and send us the output." });
  if (d.env.FNCHAIN_DEBUG && e instanceof Error && e.stack) d.err(e.stack);
  if (err.shown) return err.exit;
  if (app.json) {
    d.out(JSON.stringify(err.toJSON(), null, 2));
    return err.exit;
  }
  const { c } = app;
  d.err(`${c.bad("✗")} ${err.message}`);
  if (err.fix) d.err(`  ${c.muted(err.fix)}`);
  const rid = err.body?.request_id;
  if (rid) d.err(c.muted(`  request ${rid}`));
  if (err.body?.pay_url) d.err(`  Top up: ${err.body.pay_url}`);
  return err.exit;
}
