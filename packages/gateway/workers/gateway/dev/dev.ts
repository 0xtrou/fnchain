// Dev only. Fixed keys and secrets for the local gateway stack, shared by
// seed.ts and smoke.ts. The values match the `.dev.vars.example` files.
import { createHmac } from "node:crypto";

export const GATEWAY = process.env.GATEWAY_ORIGIN ?? "http://127.0.0.1:8787";
export const STATE_DIR = process.env.DEV_STATE ?? ".dev-state";

export const SECRETS = {
  INTERNAL_SECRET: "dev-internal-secret",
  SESSION_SECRET: "dev-session-secret",
  KEY_PEPPER: "dev-key-pepper",
  FEEDBACK_SECRET: "dev-feedback-secret",
};

// Well-formed keys: prefix + 43 base62 characters.
export const TEST_KEY = `fnchain_test_${"T".repeat(43)}`;
export const LIVE_KEY = `fnchain_live_${"L".repeat(43)}`;
export const REVOKED_KEY = `fnchain_test_${"R".repeat(43)}`;

export const ACCOUNT_ID = "acc_dev";
export const SESSION_ID = "ses_dev";

/** fnchain_identity_core::key_hash */
export function keyHash(key: string): string {
  return createHmac("sha256", SECRETS.KEY_PEPPER).update(key).digest("hex");
}

/** fnchain_identity_core::sign_session */
export function sessionToken(exp: number): string {
  const payload = Buffer.from(JSON.stringify({ sid: SESSION_ID, account_id: ACCOUNT_ID, exp })).toString("base64url");
  const sig = createHmac("sha256", SECRETS.SESSION_SECRET).update(payload).digest("hex");
  return `fnchains.${payload}.${sig}`;
}

export const SESSION_EXP = Date.UTC(2099, 0, 1);
