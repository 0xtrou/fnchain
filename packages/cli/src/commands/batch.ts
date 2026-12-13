// `fnchain call <api> --batch <file|->`: one input per line (NDJSON), one result per line out, printed
// as each call finishes. A few calls run at once (--concurrency, 4 by default, at most 16); the input is
// read as the pool frees up, so a file of a million lines uses the memory of a handful. Rate limits are
// waited out (Retry-After, else 1, 2, 4, 8 s). A failed line does not stop the batch, except when no
// later line can succeed either: not signed in, not allowed, or out of credits.
import { createReadStream } from "node:fs";
import type { App } from "../app";
import type { Parsed } from "../builder";
import { type ApiErrorBody, CliError, EXIT, exitFor, usage } from "../errors";
import { retryAfter } from "../http";
import { lines, pool } from "../stream";

export type BatchResult =
  | { line: number; ok: true; status: number; request_id: string | null; credits_used: string | null; output: unknown }
  | { line: number; ok: false; status: number | null; request_id: string | null; error: { code: string; message: string } };

const RETRIES = 4;
const FATAL = new Set<number>([EXIT.unauthorized, EXIT.insufficientCredits]);

export async function batch(app: App, p: Parsed, route: { method: string; path: string }, headers: Record<string, string>): Promise<void> {
  const source = String(p.flags.batch);
  const limit = Number(p.flags.concurrency);
  if (!Number.isInteger(limit) || limit < 1 || limit > 16) throw usage("--concurrency must be a whole number from 1 to 16.");
  const input = source === "-" ? app.stdin : createReadStream(source, { encoding: "utf8" });
  let fatal = null as CliError | null;
  let ok = 0;
  let failed = 0;
  let credits = 0n;
  let stopped = false;
  const off = app.onInterrupt(async () => {
    stopped = true;
  });

  const one = async ({ n, text }: { n: number; text: string }): Promise<BatchResult> => {
    let body: unknown;
    try {
      body = JSON.parse(text);
    } catch {
      return { line: n, ok: false, status: null, request_id: null, error: { code: "cli.invalid_json", message: "This line is not valid JSON." } };
    }
    if (fatal) return { line: n, ok: false, status: null, request_id: null, error: { code: fatal.code, message: "Not sent: an earlier line failed for a reason every line would." } };
    for (let attempt = 0; ; attempt++) {
      const r = await app.api.open("api", route.path, { method: route.method, body, auth: "key", headers, timeoutMs: 120_000 });
      const rid = r.headers.get("X-Request-Id");
      if ((r.status === 429 || r.status === 503) && attempt < RETRIES) {
        await r.body?.cancel();
        await app.sleep((retryAfter(r.headers) ?? 2 ** attempt) * 1000);
        continue;
      }
      const text = await r.text();
      let data: unknown = text;
      try {
        data = text ? JSON.parse(text) : null;
      } catch {
        data = text;
      }
      if (r.status >= 200 && r.status < 300) {
        return { line: n, ok: true, status: r.status, request_id: rid, credits_used: r.headers.get("X-Credits-Used"), output: data };
      }
      const e = (data as { error?: ApiErrorBody } | null)?.error;
      const exit = exitFor(r.status, e ?? { code: `http.${r.status}`, message: "" });
      if (FATAL.has(exit) && !fatal) fatal = new CliError(e?.message ?? `HTTP ${r.status}`, { exit, code: e?.code ?? "cli.http" });
      return { line: n, ok: false, status: r.status, request_id: rid, error: { code: e?.code ?? `http.${r.status}`, message: e?.message ?? `HTTP ${r.status}` } };
    }
  };

  const emit = (r: BatchResult) => {
    if (r.ok) {
      ok++;
      if (r.credits_used && /^\d+$/.test(r.credits_used)) credits += BigInt(r.credits_used);
    } else failed++;
    app.out(JSON.stringify(r));
  };

  try {
    await pool(lines(input), limit, one, emit, Boolean(p.flags.ordered), () => stopped);
  } finally {
    off();
  }
  const { c } = app;
  if (!app.quiet) app.err(`${failed ? c.warn("●") : c.ok("✓")} ${ok} ok, ${failed} failed, ${credits} credits used.`);
  if (fatal) throw new CliError(fatal.message, { exit: fatal.exit, code: fatal.code, shown: app.json });
  if (failed) throw new CliError(`${failed} of ${ok + failed} lines failed.`, { exit: EXIT.other, code: "cli.batch_failed", shown: true });
}
