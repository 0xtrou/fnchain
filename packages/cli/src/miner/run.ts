// What `salt create2`, `salt create3` and `vanity` share: read the flags, run the thread pool with
// progress, check the salt with an independent computation (ADR-040), and print the result. Nothing
// here touches the network or a key: the search needs the deployer address and an init code hash only.
import { availableParallelism } from "node:os";
import type { App } from "../app";
import { type FlagSpec, type Parsed } from "../builder";
import { CliError, EXIT, usage } from "../errors";
import { kv } from "../output";
import { bytesFromHex, checksum, create2Address, create3Address, fromHex, hex } from "./hex";
import { keccak256 } from "./keccak";
import { compile, difficulty, pattern } from "./pattern";
import { startPool } from "./pool";
import type { Kind } from "./search";

export type SearchResult = {
  method: Kind;
  salt: string;
  address: string;
  deployer: string;
  init_code_hash?: string;
  pattern: { prefix: string; suffix: string };
  expected_attempts: number;
  attempts: number;
  threads: number;
  elapsed_ms: number;
  attempts_per_second: number;
};

type F = Omit<FlagSpec, "name" | "type" | "describe">;
export const PATTERN_FLAGS: [string, "string" | "number", string, F?][] = [
  ["prefix", "string", "Hex the address starts with, like dead or 0000."],
  ["suffix", "string", "Hex the address ends with."],
  ["leading-zero-bytes", "number", "The address starts with this many zero bytes (each one is 256 times more work)."],
];
export const RUN_FLAGS: [string, "string" | "number", string, F?][] = [
  ["salt-prefix", "string", "Up to 24 bytes of hex the salt starts with. Fixes the search, so the same flags give the same result with --threads 1. Random when omitted."],
  ["threads", "number", "Worker threads. Default: one per CPU core."],
  ["max-attempts", "number", "Give up after this many attempts, in total."],
  ["timeout", "number", "Give up after this many seconds."],
];

const seconds = (ms: number) => (ms / 1000).toFixed(1);
const count = (n: number) => (n >= 1e9 ? `${(n / 1e9).toFixed(2)}G` : n >= 1e6 ? `${(n / 1e6).toFixed(2)}M` : n >= 1e3 ? `${(n / 1e3).toFixed(1)}k` : String(Math.round(n)));

function positive(p: Parsed, name: string): number | undefined {
  const v = p.flags[name];
  if (v === undefined) return undefined;
  if (typeof v !== "number" || !Number.isFinite(v) || v <= 0) throw usage(`--${name} must be a number above 0.`);
  return v;
}

function guard<T>(f: () => T): T {
  try {
    return f();
  } catch (e) {
    throw usage((e as Error).message);
  }
}

export type Request = { kind: Kind; deployer: string; initCodeHash?: string; initCode?: string; pattern: string | undefined };

export async function search(p: Parsed, app: App, req: Request): Promise<SearchResult> {
  const deployer = guard(() => fromHex(req.deployer, 20, "--deployer"));
  let initCodeHash: Uint8Array = new Uint8Array(32);
  if (req.kind === "create2") {
    if (!req.initCodeHash === !req.initCode) throw usage("Give exactly one of --init-code-hash and --init-code.");
    initCodeHash = guard(() => (req.initCodeHash ? fromHex(req.initCodeHash, 32, "--init-code-hash") : keccak256(bytesFromHex(req.initCode!, "--init-code"))));
  }
  const pat = guard(() => pattern({ prefix: p.flags.prefix as string | undefined, suffix: p.flags.suffix as string | undefined, zeroBytes: p.flags["leading-zero-bytes"] as number | undefined, pattern: req.pattern }));
  const constraints = guard(() => compile(pat));
  const saltPrefix = new Uint8Array(24);
  const given = p.flags["salt-prefix"] as string | undefined;
  if (given !== undefined) {
    const h = given.replace(/^0x/i, "");
    if (h.length > 48 || h.length % 2 !== 0 || !/^[0-9a-f]*$/i.test(h)) throw usage("--salt-prefix must be at most 24 bytes of hex.");
    saltPrefix.set(Buffer.from(h, "hex"));
  } else crypto.getRandomValues(saltPrefix);

  const threads = Math.floor(positive(p, "threads") ?? availableParallelism());
  const maxAttempts = positive(p, "max-attempts");
  const timeout = positive(p, "timeout");
  const expected = difficulty(pat);

  let seen = 0;
  let lastShown = app.now();
  const t0 = app.now();
  const pool = startPool({
    job: { kind: req.kind, deployer, initCodeHash, saltPrefix, constraints },
    threads,
    maxAttempts,
    timeoutMs: timeout === undefined ? undefined : timeout * 1000,
    onProgress: (n) => {
      seen += n;
      const now = app.now();
      if (app.quiet || now - lastShown < 2000) return;
      lastShown = now;
      const rate = seen / Math.max(1, now - t0) * 1000;
      app.err(`searching: ${count(seen)} attempts, ${count(rate)}/s, ${((1 - Math.exp(-seen / expected)) * 100).toFixed(0)}% chance so far`);
    },
  });
  const off = app.onInterrupt(async () => pool.stop());
  const r = await pool.result.finally(off);

  if (!r.hit) {
    const why = r.stop === "timeout" ? `the ${timeout}-second timeout` : `the limit of ${maxAttempts} attempts`;
    throw new CliError(`No salt found after ${count(r.attempts)} attempts: reached ${why}.`, { exit: EXIT.other, code: "cli.search_exhausted", fix: `Expect about ${count(expected)} attempts for this pattern. Raise --${r.stop === "timeout" ? "timeout" : "max-attempts"} or use a shorter pattern.` });
  }
  const salt = r.hit.salt;
  // Check the salt with the plain formulas, not the miner's loop, and check it matches the pattern.
  const found = req.kind === "create2" ? create2Address(deployer, salt, initCodeHash) : create3Address(deployer, salt);
  const text = Buffer.from(found).toString("hex");
  if (!text.startsWith(pat.prefix) || !text.endsWith(pat.suffix)) throw new CliError("The miner returned a salt that does not give the pattern. Nothing was printed as a result.", { code: "cli.verify_failed" });
  const elapsed = Math.max(1, r.elapsedMs);
  const out: SearchResult = {
    method: req.kind,
    salt: hex(salt),
    address: checksum(found),
    deployer: checksum(deployer),
    ...(req.kind === "create2" ? { init_code_hash: hex(initCodeHash) } : {}),
    pattern: pat,
    expected_attempts: expected,
    attempts: r.attempts,
    threads,
    elapsed_ms: elapsed,
    attempts_per_second: Math.round((r.attempts / elapsed) * 1000),
  };
  return out;
}

export function show(app: App, r: SearchResult): void {
  const { c } = app;
  app.print(
    r,
    () =>
      kv(
        [
          ["Address", c.bold(r.address)],
          ["Salt", r.salt],
          ["Method", r.method === "create2" ? "CREATE2" : "CREATE3 (solmate and Solady proxy)"],
          ["Deployer", r.deployer],
          ["Attempts", `${count(r.attempts)} in ${seconds(r.elapsed_ms)} s (${count(r.attempts_per_second)}/s on ${r.threads} threads)`],
        ],
        c,
      ),
    () => r.salt,
  );
}
