// Edge glue of the web guard (ADR-033): the per-isolate ban snapshot read
// from KV `KEYS` (`security:snapshot`, written by the security Worker), and
// watch events sent to the security Worker through the `SECURITY` service
// binding, signed with SECURITY_INGEST_SECRET (the X-Fnchain-Internal scheme;
// that secret lets the web report events and nothing else).
//
// Stale-while-revalidate like packages/security/core/src/snapshot.rs: a fresh
// copy is used for 60 s, a stale one keeps serving while one refresh runs, a
// cold isolate waits at most 300 ms, and every failure fails open (no bans;
// severe signatures are still refused).
import { decide, EMPTY_LOOKUP, lookupOf, parseBanList, responseFor, type Lookup, type SecurityEvent } from "./guard";
import { matchSevereSignature } from "./signatures";
import type { CfLike } from "./fingerprint";

export const SNAPSHOT_KEY = "security:snapshot";
export const SNAPSHOT_TTL_MS = 60_000;
export const SNAPSHOT_COLD_DEADLINE_MS = 300;
export const SNAPSHOT_RETRY_MS = 5_000;
export const EVENTS_PATH = "/internal/security/events";
export const SIGNATURE_HEADER = "X-Fnchain-Internal";

export interface Snapshot {
  ensure(waitUntil?: (p: Promise<unknown>) => void): Promise<Lookup>;
}

export const createSnapshot = (load: () => Promise<string | null>, clock: () => number = Date.now): Snapshot => {
  let lookup: Lookup | null = null;
  let loadedAt = 0;
  let failedAt = Number.NEGATIVE_INFINITY;
  let inflight: Promise<void> | null = null;
  const refresh = (): Promise<void> => {
    inflight ??= (async () => {
      try {
        lookup = lookupOf(parseBanList(await load()));
        loadedAt = clock();
      } catch {
        failedAt = clock();
      } finally {
        inflight = null;
      }
    })();
    return inflight;
  };
  return {
    async ensure(waitUntil) {
      const now = clock();
      if (lookup && now - loadedAt < SNAPSHOT_TTL_MS) return lookup;
      const mayTry = !inflight && now - failedAt >= SNAPSHOT_RETRY_MS;
      if (lookup) {
        if (mayTry) waitUntil?.(refresh());
        return lookup;
      }
      if (!mayTry && !inflight) return EMPTY_LOOKUP;
      const pending = inflight ?? refresh();
      waitUntil?.(pending);
      let timer: ReturnType<typeof setTimeout> | undefined;
      await Promise.race([pending, new Promise<void>((r) => (timer = setTimeout(r, SNAPSHOT_COLD_DEADLINE_MS)))]);
      if (timer) clearTimeout(timer);
      return lookup ?? EMPTY_LOOKUP;
    },
  };
};

const hex = (b: ArrayBuffer): string => Array.from(new Uint8Array(b), (x) => x.toString(16).padStart(2, "0")).join("");

/** `<ms>.<hex HMAC-SHA256(secret, "ms\nPOST\npath\n\nhex(sha256(body))")>`, as fnchain_shared_core::internal::sign. */
export const signInternal = async (secret: string, nowMs: number, method: string, path: string, query: string, body: string): Promise<string> => {
  const bodyHash = hex(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(body)));
  const message = `${nowMs}\n${method.toUpperCase()}\n${path}\n${query}\n${bodyHash}`;
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return `${nowMs}.${hex(await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(message)))}`;
};

interface Fetchable {
  fetch(input: string, init?: RequestInit): Promise<Response>;
}
interface KvLike {
  get(key: string): Promise<string | null>;
}
/** The bindings the guard reads. Typed here because the web app has no generated Cloudflare env types. */
export interface SecurityBindings {
  KEYS?: KvLike;
  SECURITY?: Fetchable;
  SECURITY_INGEST_SECRET?: string;
}

/** Best effort: evidence may be lost, traffic never is. */
export const report = async (env: SecurityBindings, events: SecurityEvent[]): Promise<void> => {
  if (!env.SECURITY || !env.SECURITY_INGEST_SECRET || events.length === 0) return;
  const body = JSON.stringify({ events });
  try {
    const sig = await signInternal(env.SECURITY_INGEST_SECRET, Date.now(), "POST", EVENTS_PATH, "", body);
    await env.SECURITY.fetch(`https://security.internal${EVENTS_PATH}`, {
      method: "POST",
      headers: { "content-type": "application/json", [SIGNATURE_HEADER]: sig },
      body,
    });
  } catch {
    // Reporting never blocks or breaks a page.
  }
};

const newEventId = (): string => `sev_${crypto.randomUUID().replace(/-/g, "")}`;

let snapshot: Snapshot | null = null;
let snapshotEnv: SecurityBindings | null = null;
const snapshotFor = (env: SecurityBindings): Snapshot => {
  if (!snapshot || snapshotEnv !== env) {
    snapshotEnv = env;
    snapshot = createSnapshot(async () => {
      if (!env.KEYS) throw new Error("KEYS binding missing");
      return env.KEYS.get(SNAPSHOT_KEY);
    });
  }
  return snapshot;
};

export interface GuardDeps {
  env: SecurityBindings;
  cf: CfLike | undefined;
  waitUntil: (p: Promise<unknown>) => void;
}

/** Run the guard for one request: the refusal, or null to go on. Never throws; fails open except a severe signature. */
export async function guardRequest(request: Request, deps: GuardDeps): Promise<Response | null> {
  try {
    const bans = await snapshotFor(deps.env).ensure(deps.waitUntil).catch(() => EMPTY_LOOKUP);
    const verdict = await decide({ request, cf: deps.cf, bans, now: Date.now(), newId: newEventId });
    if (verdict.event) deps.waitUntil(report(deps.env, [verdict.event]));
    return responseFor(verdict.action);
  } catch {
    return matchSevereSignature(request.url) ? responseFor("refuse404") : null;
  }
}
