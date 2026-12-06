// Worker thread entry: runs one slice of a search and reports progress. Built as its own file
// (dist/miner-worker.js) next to the CLI bundle.
import { parentPort, workerData } from "node:worker_threads";
import { type Hit, type Job, mine } from "./search";

export type ToMain = { t: "progress"; attempts: number } | { t: "done"; attempts: number; hit: Hit | null };

if (parentPort) {
  const port = parentPort;
  const job = workerData as Job;
  let total = 0;
  let unsent = 0;
  let last = Date.now();
  const hit = mine(job, (n) => {
    total += n;
    unsent += n;
    const now = Date.now();
    if (now - last >= 200) {
      port.postMessage({ t: "progress", attempts: unsent } satisfies ToMain);
      unsent = 0;
      last = now;
    }
    return true;
  });
  port.postMessage({ t: "done", attempts: hit ? total + hit.attempts : total, hit } satisfies ToMain);
}
