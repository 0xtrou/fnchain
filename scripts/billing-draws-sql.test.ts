// The draw statements of packages/billing/workers/billing/src/store.rs, run on SQLite the way a D1
// batch runs them: one transaction at a time, never interleaved. Two requests that read the same
// draw state must not both be saved, or one pull would pay for several draws.
import { Database } from 'bun:sqlite';
import { expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { sqlLiterals } from './check-sql-plans';

const ROOT = join(import.meta.dir, '..');
const STORE = join(ROOT, 'packages/billing/workers/billing/src/store.rs');

/** The two statements of `save_draws`, in the order the code puts them in the batch. */
function saveDrawsStatements(): { insert: string; update: string; insertFirst: boolean } {
  const lits = sqlLiterals(STORE).map((s) => s.sql);
  const iInsert = lits.findIndex((s) => s.startsWith('INSERT INTO draw ('));
  const iUpdate = lits.findIndex((s) => s.startsWith('UPDATE draw_state SET pity'));
  expect(iInsert).toBeGreaterThanOrEqual(0);
  expect(iUpdate).toBeGreaterThanOrEqual(0);
  return { insert: lits[iInsert]!, update: lits[iUpdate]!, insertFirst: iInsert < iUpdate };
}

function schema(): Database {
  const db = new Database(':memory:');
  db.exec(readFileSync(join(ROOT, 'packages/billing/migrations/0100_billing.sql'), 'utf8'));
  db.exec("INSERT INTO draw_state (account_id, pulls_current, updated_at) VALUES ('acc_1', 1, 0)");
  return db;
}

type Seen = { version: number; pity: number; carried: number; current: number };

const read = (db: Database): Seen =>
  db
    .query('SELECT version, pity, pulls_carried AS carried, pulls_current AS current FROM draw_state WHERE account_id = ?1')
    .get('acc_1') as Seen;

/** One `save_draws` call: the batch is a transaction, then the caller asks if its first pull exists. */
function save(db: Database, seen: Seen, id: string): boolean {
  const { insert, update, insertFirst } = saveDrawsStatements();
  const doInsert = () => db.query(insert).run(id, 'acc_1', 1, 'common', 'r1', seen.pity, seen.pity + 1, 0, 5, seen.version);
  const doUpdate = () => db.query(update).run('acc_1', seen.pity + 1, seen.carried, seen.current - 1, null, 5, seen.version);
  db.transaction(() => (insertFirst ? [doInsert, doUpdate] : [doUpdate, doInsert]).forEach((f) => f()))();
  const row = db.query('SELECT COUNT(*) AS n FROM draw WHERE id = ?1').get(id) as { n: number };
  return row.n > 0;
}

test('the pulls go into the batch before the version is bumped', () => {
  expect(saveDrawsStatements().insertFirst).toBe(true);
});

test('two requests that read the same draw state save one pull, not two', () => {
  const db = schema();
  const a = read(db);
  const b = read(db); // the second request read before the first one saved
  expect(save(db, a, 'pull_a')).toBe(true);
  expect(save(db, b, 'pull_b')).toBe(false);
  const rows = db.query('SELECT id FROM draw WHERE account_id = ?1').all('acc_1') as { id: string }[];
  expect(rows.map((r) => r.id)).toEqual(['pull_a']);
  expect(read(db)).toMatchObject({ version: 1, current: 0 });
});

test('many requests at once still save exactly one pull', () => {
  const db = schema();
  const seen = Array.from({ length: 20 }, () => read(db));
  const won = seen.map((s, i) => save(db, s, `pull_${i}`)).filter(Boolean);
  expect(won.length).toBe(1);
  expect((db.query('SELECT COUNT(*) AS n FROM draw').get() as { n: number }).n).toBe(1);
});

test('a request that read the current version is saved', () => {
  const db = schema();
  expect(save(db, read(db), 'pull_1')).toBe(true);
  db.exec("UPDATE draw_state SET pulls_current = 2 WHERE account_id = 'acc_1'");
  expect(save(db, read(db), 'pull_2')).toBe(true);
  expect(read(db)).toMatchObject({ version: 2, current: 1 });
});
