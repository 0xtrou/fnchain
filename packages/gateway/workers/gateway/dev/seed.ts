// Dev only. Prepares the local D1 for the gateway stack: applies the identity
// and feedback migrations and inserts one account, a test key, a live key, a
// revoked key and a signed-in session. Run from packages/gateway/workers/gateway:
//   bun dev/seed.ts
import { mkdirSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { ACCOUNT_ID, LIVE_KEY, REVOKED_KEY, SESSION_EXP, SESSION_ID, STATE_DIR, TEST_KEY, keyHash } from "./dev";

const here = resolve(import.meta.dir, "..");
const state = resolve(here, STATE_DIR);
const now = Date.now();

function wrangler(cwd: string, args: string[]) {
  const p = Bun.spawnSync(["bunx", "wrangler", ...args], { cwd, stdout: "inherit", stderr: "inherit" });
  if (p.exitCode !== 0) throw new Error(`wrangler ${args.join(" ")} failed`);
}

for (const dir of ["../../../identity/workers/auth", "../../../feedback/workers/feedback"]) {
  wrangler(resolve(here, dir), ["d1", "migrations", "apply", "fnchain-core", "--local", "--persist-to", state]);
}

const key = (id: string, k: string, mode: string, revoked: boolean) =>
  `INSERT OR REPLACE INTO api_key (id, account_id, name, prefix, hash, mode, created_at, revoked_at) ` +
  `VALUES ('${id}', '${ACCOUNT_ID}', '${id}', '${k.slice(0, 12)}', '${keyHash(k)}', '${mode}', ${now}, ${revoked ? now : "NULL"});`;

const sql = [
  `INSERT OR REPLACE INTO account (id, email, name, status, created_at) VALUES ('${ACCOUNT_ID}', 'dev@mail.localhost', 'Dev', 'active', ${now});`,
  key("key_dev_test", TEST_KEY, "test", false),
  key("key_dev_live", LIVE_KEY, "live", false),
  key("key_dev_revoked", REVOKED_KEY, "test", true),
  `INSERT OR REPLACE INTO session (id, account_id, created_at, expires_at) VALUES ('${SESSION_ID}', '${ACCOUNT_ID}', ${now}, ${SESSION_EXP});`,
  `DELETE FROM feedback;`,
].join("\n");

mkdirSync(state, { recursive: true });
const file = resolve(state, "seed.sql");
writeFileSync(file, sql);
wrangler(resolve(here, "../../../identity/workers/auth"), ["d1", "execute", "fnchain-core", "--local", "--persist-to", state, "--file", file]);
console.log("seeded: account acc_dev, keys test/live/revoked, session ses_dev");
