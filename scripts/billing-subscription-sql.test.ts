// The subscription writes a customer's own request makes (cap, cancel, draw rewards) must change one
// thing each. A webhook (revoked, past due) may land between the request's read and its write; if the
// request saved the whole row it read, it would put the old status and period back and a revoked plan
// would be active again, with whatever cap the customer chose.
import { Database } from 'bun:sqlite';
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sqlLiterals } from './check-sql-plans';

const ROOT = join(import.meta.dir, '..');
const STORE = join(ROOT, 'packages/billing/workers/billing/src/store.rs');
const sql = (prefix: string): string => {
  const hit = sqlLiterals(STORE).find((s) => s.sql.startsWith(prefix));
  expect(hit, prefix).toBeDefined();
  return hit!.sql;
};

function sub(): Database {
  const db = new Database(':memory:');
  db.exec(readFileSync(join(ROOT, 'packages/billing/migrations/0100_billing.sql'), 'utf8'));
  db.exec(`INSERT INTO subscription (account_id, plan_id, billing, status, period_start, period_end, paid_until,
    cap_credits, created_at, updated_at) VALUES ('acc_1', 'pro', 'month', 'active', 0, 5000, 5000, 0, 0, 0)`);
  return db;
}

/** What a webhook does while the customer's request is in flight: the plan is revoked. */
function revoke(db: Database): void {
  db.exec("UPDATE subscription SET status = 'canceled', period_end = 100 WHERE account_id = 'acc_1'");
}

const row = (db: Database) => db.query('SELECT * FROM subscription WHERE account_id = ?1').get('acc_1') as Record<string, unknown>;

test('setting the cap leaves a status the webhook just changed alone', () => {
  const db = sub();
  revoke(db);
  db.query(sql('UPDATE subscription SET cap_credits')).run('acc_1', null, 9);
  expect(row(db)).toMatchObject({ status: 'canceled', period_end: 100, cap_credits: null, updated_at: 9 });
});

test('cancelling at period end leaves status and period alone', () => {
  const db = sub();
  revoke(db);
  db.query(sql('UPDATE subscription SET cancel_at_period_end')).run('acc_1', 1, 9);
  expect(row(db)).toMatchObject({ status: 'canceled', period_end: 100, cancel_at_period_end: 1 });
});

test('a won plan upgrade leaves status and period alone', () => {
  const db = sub();
  revoke(db);
  db.query(sql('UPDATE subscription SET upgrade_plan_id')).run('acc_1', 'max', 777, 9);
  expect(row(db)).toMatchObject({ status: 'canceled', period_end: 100, upgrade_plan_id: 'max', upgrade_until: 777 });
});

test('won invoice discounts add up to the whole invoice and no further', () => {
  const db = sub();
  const add = sql('UPDATE subscription SET next_invoice_discount_bps');
  db.query(add).run('acc_1', 2_500, 1);
  db.query(add).run('acc_1', 2_500, 2);
  expect(row(db)).toMatchObject({ next_invoice_discount_bps: 5_000 });
  db.query(add).run('acc_1', 9_000, 3);
  expect(row(db)).toMatchObject({ next_invoice_discount_bps: 10_000 });
});
