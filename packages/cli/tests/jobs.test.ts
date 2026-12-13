// `fnchain jobs`: list, show (with --wait), result and cancel against a fake gateway.
import { describe, expect, test } from "bun:test";
import { mkdtempSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { EXIT } from "../src/errors";
import { HOST, apiError, cli, json, server, signedIn } from "./helpers";

const job = (status: string, over: Record<string, unknown> = {}) => ({
  job_id: "job_1",
  api: "evm.merkle.distribution",
  api_version: 1,
  status,
  progress: status === "running" ? 0.5 : null,
  priority: false,
  created_at: "2026-12-06T17:00:00Z",
  started_at: null,
  finished_at: null,
  ...over,
});
const done = job("succeeded", {
  finished_at: "2026-12-06T17:00:05Z",
  credits_used: "0.05",
  summary: { root: "0xabc", rows: 2 },
  result: { url: "/v1/jobs/job_1/result", content_type: "application/x-ndjson", bytes: 12, rows: 2, expires_at: "2026-12-13T17:00:05Z" },
});

describe("jobs", () => {
  test("list prints one row per job, ids with --quiet", async () => {
    const s = server({ [`GET ${HOST.api}/v1/jobs`]: () => json({ jobs: [done, job("queued", { job_id: "job_2" })] }) });
    const r = await cli(["jobs", "list"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(0);
    expect(r.out).toContain("evm.merkle.distribution");
    expect(r.out).toContain("succeeded");
    const quiet = await cli(["jobs", "list", "--quiet"], { fetch: s.fetch, store: () => signedIn() });
    expect(quiet.out).toBe("job_1\njob_2");
  });

  test("show --wait polls until the job has finished", async () => {
    const answers = [job("queued"), job("running"), done];
    const s = server({ [`GET ${HOST.api}/v1/jobs/job_1`]: () => json(answers.shift() ?? done) });
    const r = await cli(["jobs", "show", "job_1", "--wait", "--json"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(0);
    expect(JSON.parse(r.out).summary.root).toBe("0xabc");
    expect(s.seen.filter((x) => x.url.pathname === "/v1/jobs/job_1").length).toBe(3);
  });

  test("show of a failed job exits non-zero with its code", async () => {
    const s = server({ [`GET ${HOST.api}/v1/jobs/job_1`]: () => json(job("failed", { error: { code: "evm.range_too_dense", message: "too many logs" } })) });
    const r = await cli(["jobs", "show", "job_1"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(EXIT.other);
    expect(r.out).toContain("evm.range_too_dense");
  });

  test("show --wait gives up after --timeout", async () => {
    const s = server({ [`GET ${HOST.api}/v1/jobs/job_1`]: () => json(job("running")) });
    const r = await cli(["jobs", "show", "job_1", "--wait", "--timeout", "5"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(EXIT.other);
    expect(r.err).toContain("still running");
    // 5 s at one poll every 2 s: the first read and 3 more.
    expect(s.seen.length).toBe(4);
  });

  test("result writes the file with --out and streams it otherwise", async () => {
    const body = '{"a":1}\n{"b":2}\n';
    const s = server({ [`GET ${HOST.api}/v1/jobs/job_1/result`]: () => new Response(body, { headers: { "Content-Type": "application/x-ndjson" } }) });
    const dir = mkdtempSync(join(tmpdir(), "fnchain-jobs-"));
    const file = join(dir, "out.ndjson");
    const r = await cli(["jobs", "result", "job_1", "--out", file], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(0);
    expect(readFileSync(file, "utf8")).toBe(body);
    const piped = await cli(["jobs", "result", "job_1"], { fetch: s.fetch, store: () => signedIn() });
    expect(piped.stdout.join("")).toBe(body);
  });

  test("result of an unknown job is the API error", async () => {
    const s = server({ [`GET ${HOST.api}/v1/jobs/nope/result`]: () => apiError(404, "jobs.not_found", "No job with this id.") });
    const r = await cli(["jobs", "result", "nope"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).not.toBe(0);
    expect(r.err).toContain("No job with this id.");
  });

  test("cancel posts to the job and prints its new status", async () => {
    const s = server({ [`POST ${HOST.api}/v1/jobs/job_1/cancel`]: () => json(job("cancelled", { credits_used: "0" })) });
    const r = await cli(["jobs", "cancel", "job_1", "--quiet"], { fetch: s.fetch, store: () => signedIn() });
    expect(r.code).toBe(0);
    expect(r.out).toBe("cancelled");
  });
});
