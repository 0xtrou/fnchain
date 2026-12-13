/**
 * Payment e2e against the Polar sandbox (tests/e2e-payments). Usage:
 *   bun run test:payments
 *
 * Needs FNCHAIN_POLAR_SANDBOX_API_KEY (an organization access token from sandbox.polar.sh) and
 * the products made by `bun scripts/polar-setup.ts --sandbox` (deploy/sandbox.local.json, gitignored).
 *
 * 1. `polar webhook listen --print-secret` gives the secret the forwarded events are signed with.
 * 2. The local stack starts with --polar-sandbox: billing creates real sandbox checkouts.
 * 3. `polar webhook listen` forwards the organization's sandbox events to the local billing
 *    Worker, signed like production deliveries, so the real webhook handler runs.
 * 4. The test pays each checkout with Stripe's test card in a headless browser.
 * The stack and the listener are stopped at the end.
 */
import { spawn, spawnSync } from 'node:child_process';
import { resolve } from 'node:path';

const ROOT = resolve(import.meta.dir, '..');
const TOKEN = process.env.FNCHAIN_POLAR_SANDBOX_API_KEY;
if (!TOKEN) throw new Error('Set FNCHAIN_POLAR_SANDBOX_API_KEY (a sandbox.polar.sh organization access token)');
const polarEnv = { ...process.env, POLAR_ACCESS_TOKEN: TOKEN, POLAR_ENVIRONMENT: 'sandbox' };
const POLAR = resolve(ROOT, 'node_modules/.bin/polar');
const WEBHOOK = 'http://127.0.0.1:8789/v1/webhooks/polar';
const log = (m: string) => console.log(`[payments] ${m}`);

const secret = spawnSync(POLAR, ['webhook', 'listen', '--print-secret'], { env: polarEnv, encoding: 'utf8' });
if (secret.status !== 0 || !secret.stdout.trim()) throw new Error(`polar webhook listen --print-secret failed:\n${secret.stderr}`);
const env = { ...process.env, FNCHAIN_POLAR_SANDBOX_WEBHOOK_SECRET: secret.stdout.trim() };

const run = (args: string[]) => spawnSync('bun', args, { cwd: ROOT, env, stdio: 'inherit' }).status ?? 1;
let code = 1;
if (run(['scripts/dev.ts', '--detach', '--no-web', '--polar-sandbox']) !== 0) throw new Error('the local stack did not start');
const listener = spawn(POLAR, ['webhook', 'listen', WEBHOOK], { env: polarEnv, stdio: ['ignore', 'pipe', 'pipe'] });
listener.stdout.on('data', (d: Buffer) => process.stdout.write(`[polar] ${String(d).replace(/Secret\s+\S+/g, 'Secret      (hidden)')}`));
listener.stderr.on('data', (d: Buffer) => process.stderr.write(`[polar] ${d}`));
try {
  await Bun.sleep(3000);
  log(`forwarding sandbox webhooks to ${WEBHOOK}`);
  code = spawnSync('bun', ['test', 'tests/e2e-payments', '--bail'], { cwd: ROOT, env: { ...env, FNCHAIN_PAYMENTS_E2E: '1' }, stdio: 'inherit' }).status ?? 1;
} finally {
  listener.kill();
  run(['scripts/dev.ts', 'stop']);
}
process.exit(code);
