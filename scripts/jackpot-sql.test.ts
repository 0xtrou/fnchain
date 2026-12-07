// The free jackpot's D1 spin batch (DEC-070, ADR-046), run on SQLite with every migration. The
// statements are read from packages/billing/core/src/jackpot.rs (`jackpot::sql`), so this tests the
// SQL the AccountDO sends. D1 runs a batch as one transaction and one writer at a time; here each
// batch is a transaction on one connection, which gives the same order.
import { Database } from 'bun:sqlite';
import { beforeEach, describe, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { migrationFiles, sqlLiterals } from './check-sql-plans';

const ROOT = join(import.meta.dir, '..');
const stmts = sqlLiterals(join(ROOT, 'packages/billing/core/src/jackpot.rs')).map((s) => s.sql);
const pick = (prefix: string): string => {
  const s = stmts.find((x) => x.startsWith(prefix));
  if (!s) throw new Error(`no statement starting with ${prefix}`);
  return s;
};
const SQL = {
  seed: pick('INSERT OR IGNORE INTO jackpot_pot'),
  claim: pick('INSERT OR IGNORE INTO jackpot_spin'),
  take: pick('UPDATE jackpot_pot'),
  win: pick("UPDATE jackpot_spin SET status = 'won'"),
  drop: pick('DELETE FROM jackpot_spin'),
  outcome: pick('SELECT p.remaining'),
};

const POT = 'test-jackpot:human';
const DAY = 20_000;
const CAP = 4;

type Spin = { id: string; account?: string; prize: number; ip?: string; day?: number };
type Outcome = { remaining: number; status: string | null; awarded: number | null };

let db: Database;

beforeEach(() => {
  db = new Database(':memory:');
  for (const m of migrationFiles()) db.exec(readFileSync(m.path, 'utf8'));
});

/** One spin batch, as `take_from_pot` sends it. */
function spin(s: Spin, total = 1_000_000): Outcome {
  const day = s.day ?? DAY;
  const at = day * 86_400_000 + 1_000;
  const run = db.transaction(() => {
    db.query(SQL.seed).run(POT, total, at);
    db.query(SQL.claim).run(s.id, s.account ?? 'acc_1', POT, 'web', null, s.prize, s.ip ?? 'ip-a', day, 'a•••@g•••', at, at + 4 * 3_600_000, CAP);
    db.query(SQL.take).run(POT, s.prize, s.id, at);
    db.query(SQL.win).run(s.id, POT);
    db.query(SQL.drop).run(s.id);
    return db.query(SQL.outcome).get(s.id, POT) as Outcome;
  });
  return run();
}

const remaining = () => (db.query('SELECT remaining FROM jackpot_pot WHERE id = ?1').get(POT) as { remaining: number }).remaining;
const rows = () => (db.query('SELECT COUNT(*) AS n FROM jackpot_spin').get() as { n: number }).n;

describe('jackpot spin batch', () => {
  test('a spin takes its prize and records the win', () => {
    expect(spin({ id: 's1', prize: 250_000 })).toEqual({ remaining: 750_000, status: 'won', awarded: 250_000 });
    expect(remaining()).toBe(750_000);
  });

  test('a pot with less than the prize gives what is left, then closes', () => {
    expect(spin({ id: 's1', prize: 900_000 }).awarded).toBe(900_000);
    expect(spin({ id: 's2', prize: 250_000 })).toEqual({ remaining: 0, status: 'won', awarded: 100_000 });
    expect(spin({ id: 's3', prize: 50_000 })).toEqual({ remaining: 0, status: null, awarded: null });
    expect(rows()).toBe(2);
  });

  test('sending the same spin again changes nothing', () => {
    const first = spin({ id: 's1', prize: 100_000 });
    expect(spin({ id: 's1', prize: 100_000 })).toEqual(first);
    spin({ id: 's2', prize: 50_000 });
    // After another spin moved the pot, the retry still reports its own award and takes nothing.
    expect(spin({ id: 's1', prize: 100_000 })).toEqual({ remaining: 850_000, status: 'won', awarded: 100_000 });
    expect(remaining()).toBe(850_000);
    expect(rows()).toBe(2);
  });

  test('a retry of a spin that found the pot empty stays empty', () => {
    spin({ id: 's1', prize: 1_000_000 });
    expect(spin({ id: 's2', prize: 50_000 }).status).toBeNull();
    expect(spin({ id: 's2', prize: 50_000 }).status).toBeNull();
    expect(remaining()).toBe(0);
  });

  test('the address cap counts wins only, per UTC day, across accounts', () => {
    for (let i = 0; i < CAP; i++) expect(spin({ id: `s${i}`, account: `acc_${i}`, prize: 50_000 }).status).toBe('won');
    const before = remaining();
    expect(spin({ id: 'over', account: 'acc_9', prize: 50_000 })).toEqual({ remaining: before, status: null, awarded: null });
    expect(remaining()).toBe(before);
    expect(spin({ id: 'other-ip', prize: 50_000, ip: 'ip-b' }).status).toBe('won');
    expect(spin({ id: 'next-day', prize: 50_000, day: DAY + 1 }).status).toBe('won');
  });

  test('many spins never take more than the pot', () => {
    const total = 50_000_000;
    const prizes = [50_000, 100_000, 250_000, 500_000, 1_000_000];
    let given = 0;
    let n = 0;
    for (let i = 0; i < 1_000; i++) {
      const o = spin({ id: `s${i}`, prize: prizes[(i * 7919) % prizes.length]!, ip: `ip-${i}` }, total);
      expect(o.remaining).toBeGreaterThanOrEqual(0);
      if (o.status === 'won') {
        given += o.awarded ?? 0;
        n++;
      }
    }
    expect(given).toBe(total);
    expect(remaining()).toBe(0);
    expect(rows()).toBe(n);
  });
});
