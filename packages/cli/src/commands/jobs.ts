// jobs list | show | result | cancel. Queued APIs answer 202 with a job id; these read the job back
// through the gateway (`/v1/jobs`, MEM-042). They use SNAPFZZ_API_KEY when set, like `call`.
import { writeFileSync } from "node:fs";
import type { App } from "../app";
import { command } from "../builder";
import { CliError, EXIT, fromApi } from "../errors";
import { enc, q } from "../http";
import { ago, kv, table } from "../output";

export type Job = {
  job_id: string;
  api: string;
  api_version: number;
  status: "queued" | "running" | "succeeded" | "failed" | "cancelled";
  progress: number | null;
  priority: boolean;
  created_at: string;
  started_at: string | null;
  finished_at: string | null;
  credits_used?: string;
  summary?: unknown;
  result?: { url: string; content_type: string | null; bytes: number | null; rows: number | null; expires_at: string };
  result_expired?: boolean;
  error?: { code: string | null; message: string | null };
};

const DONE = new Set(["succeeded", "failed", "cancelled"]);
const POLL_MS = 2000;

export const finished = (j: Job): boolean => DONE.has(j.status);

function statusOf(app: App, j: Job): string {
  const { c } = app;
  if (j.status === "succeeded") return c.ok("succeeded");
  if (j.status === "failed") return c.bad("failed");
  if (j.status === "cancelled") return c.muted("cancelled");
  const pct = typeof j.progress === "number" ? ` ${Math.round(j.progress * 100)}%` : "";
  return c.info(`${j.status}${pct}`);
}

const getJob = async (app: App, id: string): Promise<Job> => (await app.api.call<Job>("api", `/v1/jobs/${enc(id)}`, { auth: "key" })).data;

function details(app: App, j: Job): string {
  const { c } = app;
  const lines = [
    kv(
      [
        ["Job", c.bold(j.job_id)],
        ["API", `${j.api} v${j.api_version}`],
        ["Status", statusOf(app, j)],
        ["Priority", j.priority ? "yes" : "no"],
        ["Created", ago(j.created_at)],
        ["Finished", j.finished_at ? ago(j.finished_at) : null],
        ["Credits", j.credits_used ?? null],
        ["Result", j.result ? `${j.result.content_type ?? "file"}, ${j.result.bytes ?? 0} bytes${j.result.rows != null ? `, ${j.result.rows} rows` : ""}` : j.result_expired ? c.muted("expired") : null],
        ["Error", j.error ? `${j.error.code ?? ""} ${j.error.message ?? ""}`.trim() : null],
      ],
      c,
    ),
  ];
  if (j.summary !== undefined) lines.push("", c.bold("Summary"), JSON.stringify(j.summary, null, 2));
  if (j.result) lines.push("", c.muted(`Download with snapfzz jobs result ${j.job_id} --out <file>`));
  return lines.join("\n");
}

export const list = command<App>("jobs.list", "1.0.0")
  .summary("List your recent jobs (queued APIs).")
  .flag("limit", "number", "Most jobs to show.", { default: 20 })
  .handle(async (p, app) => {
    const r = (await app.api.call<{ jobs: Job[] }>("api", `/v1/jobs${q({ limit: p.flags.limit as number })}`, { auth: "key" })).data;
    const jobs = r.jobs ?? [];
    const { c } = app;
    app.print(
      r,
      () => (jobs.length ? table(jobs, [{ head: "Job", get: (j) => c.muted(j.job_id) }, { head: "API", get: (j) => j.api }, { head: "Status", get: (j) => statusOf(app, j) }, { head: "Created", get: (j) => ago(j.created_at) }, { head: "Credits", get: (j) => j.credits_used ?? "", align: "right" }], c) : c.muted("No jobs yet.")),
      () => jobs.map((j) => j.job_id).join("\n"),
    );
  });

export const show = command<App>("jobs.show", "1.0.0")
  .summary("Show a job: status, summary and result file.")
  .arg("id", "The job id, like job_6g2R3Lcc9s3zhxIE5nk7vk.")
  .flag("wait", "boolean", "Wait until the job has finished.")
  .flag("timeout", "number", "Seconds to wait at most with --wait.", { default: 600 })
  .example("snapfzz jobs show job_6g2R3Lcc9s3zhxIE5nk7vk --wait")
  .handle(async (p, app) => {
    const id = p.args.id as string;
    let j = await getJob(app, id);
    if (p.flags.wait) {
      // Counted in polls, not wall time, so the wait is the same however long each request takes.
      const limit = (p.flags.timeout as number) * 1000;
      let waited = 0;
      while (!finished(j)) {
        if (waited >= limit) throw new CliError(`Job ${id} is still ${j.status} after ${p.flags.timeout as number} s.`, { code: "cli.job_timeout", exit: EXIT.other });
        await app.sleep(POLL_MS);
        waited += POLL_MS;
        j = await getJob(app, id);
      }
    }
    app.print(j, () => details(app, j), () => j.status);
    if (j.status === "failed") throw new CliError(`Job ${id} failed: ${j.error?.code ?? "unknown error"}.`, { code: j.error?.code ?? "cli.job_failed", exit: EXIT.other, shown: true });
  });

export const result = command<App>("jobs.result", "1.0.0")
  .summary("Download the result file of a finished job.")
  .arg("id", "The job id.")
  .flag("out", "string", "Write the file here instead of to standard output.")
  .example("snapfzz jobs result job_6g2R3Lcc9s3zhxIE5nk7vk --out claims.ndjson")
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const r = await app.api.open("api", `/v1/jobs/${enc(id)}/result`, { auth: "key", timeoutMs: 300_000, raw: true });
    if (r.status !== 200) {
      const text = await r.text();
      let data: unknown = text;
      try {
        data = JSON.parse(text);
      } catch {
        data = text;
      }
      throw fromApi(r.status, data);
    }
    const bytes = new Uint8Array(await r.arrayBuffer());
    const out = p.flags.out as string | undefined;
    if (out) {
      writeFileSync(out, bytes);
      app.print({ job_id: id, file: out, bytes: bytes.length }, () => `${app.c.ok("✓")} ${out} ${app.c.muted(`(${bytes.length} bytes)`)}`, () => out);
    } else {
      app.write(bytes);
    }
  });

export const cancel = command<App>("jobs.cancel", "1.0.0")
  .summary("Cancel a queued or running job. A cancelled job costs nothing.")
  .arg("id", "The job id.")
  .writes()
  .handle(async (p, app) => {
    const id = p.args.id as string;
    const j = (await app.api.call<Job>("api", `/v1/jobs/${enc(id)}/cancel`, { method: "POST", auth: "key" })).data;
    app.print(j, () => `${app.c.ok("✓")} ${id} ${statusOf(app, j)}`, () => j.status);
  });

export default [list, show, result, cancel];
