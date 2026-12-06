// The hot loop of the salt miners. Pure and synchronous: a worker thread runs it (miner/worker.ts)
// and tests run it directly. Each attempt is one Keccak block (CREATE2) or two (CREATE3), with the
// message pre-built and only the 8-byte counter at the end of the salt changing.
//
// Salt layout: 24 bytes of prefix (random, or the caller's), then a big-endian 64-bit counter. A search
// is a function of (prefix, start, step), so a result can be reproduced and workers never overlap.
import { RATE, keccakF } from "./keccak";
import { CREATE3_PROXY_HASH } from "./hex";
import { type Constraint, matches } from "./pattern";

export type Kind = "create2" | "create3";

export type Job = {
  kind: Kind;
  deployer: Uint8Array;
  /** CREATE2 only: keccak256 of the init code. */
  initCodeHash: Uint8Array;
  /** 24 bytes. */
  saltPrefix: Uint8Array;
  constraints: Constraint[];
  /** First counter, and the distance between the counters this worker tries. */
  start: number;
  step: number;
  /** Stop after this many attempts. */
  maxAttempts: number;
};

/** `attempts` counts the tries of this call that were not yet reported to `batch`, the hit included. */
export type Hit = { counter: number; salt: Uint8Array; attempts: number };

const BATCH = 1 << 13;
export const COUNTER_AT = 24;

export function saltOf(prefix: Uint8Array, counter: number): Uint8Array {
  const salt = new Uint8Array(32);
  salt.set(prefix, 0);
  const dv = new DataView(salt.buffer);
  dv.setUint32(COUNTER_AT, Math.floor(counter / 2 ** 32));
  dv.setUint32(COUNTER_AT + 4, counter >>> 0);
  return salt;
}

/**
 * Try counters until one gives a matching address, the budget is spent, or `batch` says stop.
 * `batch(n)` is called after every `n` attempts and returns false to stop the search.
 */
export function mine(job: Job, batch: (attempts: number) => boolean): Hit | null {
  const state = new Uint32Array(50);
  const out = new Uint8Array(state.buffer);
  const block = new Uint8Array(RATE);
  const block32 = new Uint32Array(block.buffer);
  const dv = new DataView(block.buffer);
  const tail = new Uint8Array(RATE);
  const tail32 = new Uint32Array(tail.buffer);
  const create3 = job.kind === "create3";

  block[0] = 0xff;
  block.set(job.deployer, 1);
  block.set(job.saltPrefix, 21);
  block.set(create3 ? CREATE3_PROXY_HASH : job.initCodeHash, 53);
  block[85] = 0x01;
  block[RATE - 1] = 0x80;
  tail[0] = 0xd6;
  tail[1] = 0x94;
  tail[22] = 0x01;
  tail[23] = 0x01;
  tail[RATE - 1] = 0x80;

  let counter = job.start;
  let done = 0;
  while (done < job.maxAttempts) {
    const n = Math.min(BATCH, job.maxAttempts - done);
    for (let i = 0; i < n; i++) {
      dv.setUint32(21 + COUNTER_AT, Math.floor(counter / 2 ** 32));
      dv.setUint32(21 + COUNTER_AT + 4, counter >>> 0);
      state.set(block32);
      state.fill(0, 34);
      keccakF(state);
      if (create3) {
        tail.set(out.subarray(12, 32), 2);
        state.set(tail32);
        state.fill(0, 34);
        keccakF(state);
      }
      if (matches(out.subarray(12, 32), job.constraints)) return { counter, salt: saltOf(job.saltPrefix, counter), attempts: i + 1 };
      counter += job.step;
    }
    done += n;
    if (!batch(n)) return null;
  }
  return null;
}
