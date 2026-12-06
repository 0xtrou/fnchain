// Runs a search on one worker thread per CPU core. Worker i tries counters i, i+n, i+2n, ... so the
// threads never overlap. The first hit stops the rest. Works under Node (the shipped bundle loads
// dist/miner-worker.js) and under bun from source (worker.ts).
import { Worker } from "node:worker_threads";
import type { ToMain } from "./worker";
import type { Hit, Job } from "./search";

export type PoolOptions = {
  job: Omit<Job, "start" | "step" | "maxAttempts">;
  threads: number;
  /** Total budget across all threads; unlimited when omitted. */
  maxAttempts?: number;
  timeoutMs?: number;
  /** Called about every 200 ms per thread with the attempts since its last call. */
  onProgress?: (attempts: number) => void;
};

export type Stop = "found" | "max_attempts" | "timeout" | "stopped";
export type PoolResult = { hit: Pick<Hit, "counter" | "salt"> | null; attempts: number; elapsedMs: number; stop: Stop };

const WORKER = new URL(import.meta.url.endsWith(".ts") ? "./worker.ts" : "./miner-worker.js", import.meta.url);

export function startPool(o: PoolOptions): { result: Promise<PoolResult>; stop: () => void } {
  const n = Math.max(1, Math.floor(o.threads));
  const budget = o.maxAttempts === undefined ? Number.MAX_SAFE_INTEGER : Math.ceil(o.maxAttempts / n);
  const t0 = Date.now();
  const workers: Worker[] = [];
  const per = new Array<number>(n).fill(0);
  const total = () => per.reduce((a, b) => a + b, 0);
  let live = n;
  let finish: (r: PoolResult) => void = () => {};
  let fail: (e: Error) => void = () => {};
  const result = new Promise<PoolResult>((resolve, reject) => {
    finish = resolve;
    fail = reject;
  });
  let ended = false;
  let timer: ReturnType<typeof setTimeout> | undefined;

  const end = (stop: Stop, hit: PoolResult["hit"] = null) => {
    if (ended) return;
    ended = true;
    if (timer) clearTimeout(timer);
    for (const w of workers) void w.terminate();
    finish({ hit, attempts: total(), elapsedMs: Date.now() - t0, stop });
  };

  for (let i = 0; i < n; i++) {
    const job: Job = { ...o.job, start: i, step: n, maxAttempts: budget };
    const w = new Worker(WORKER, { workerData: job });
    workers.push(w);
    w.on("message", (m: ToMain) => {
      if (m.t === "progress") {
        per[i]! += m.attempts;
        o.onProgress?.(m.attempts);
        return;
      }
      per[i] = m.attempts;
      if (m.hit) end("found", { counter: m.hit.counter, salt: m.hit.salt });
      else if (--live === 0) end("max_attempts");
    });
    w.on("error", (e) => {
      if (ended) return;
      ended = true;
      if (timer) clearTimeout(timer);
      for (const x of workers) void x.terminate();
      fail(e);
    });
  }
  if (o.timeoutMs !== undefined) timer = setTimeout(() => end("timeout"), o.timeoutMs);
  return { result, stop: () => end("stopped") };
}
