// Free grants once per mailbox, none for disposable addresses (DEC-072).
// - The backfill in packages/identity/migrations/0011_email_canonical.sql gives the canonical
//   address the Rust code gives (packages/identity/vectors/canonical-email.json).
// - The lookup the auth Worker runs finds the oldest account of a mailbox with an index.
// - The vendored disposable-domain list is well formed and the refresh script keeps it so.
import { Database } from 'bun:sqlite';
import { describe, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { parse, problems, render } from '../packages/identity/scripts/disposable-domains';
import { migrationFiles, sqlLiterals } from './check-sql-plans';

const ROOT = join(import.meta.dir, '..');
const vectors = JSON.parse(readFileSync(join(ROOT, 'packages/identity/vectors/canonical-email.json'), 'utf8')) as {
  cases: { email: string; canonical: string }[];
};

/** A database with every migration before 0011, then the given accounts, then the rest. */
function withAccounts(emails: string[]): Database {
  const db = new Database(':memory:');
  const files = migrationFiles();
  for (const m of files.filter((f) => f.n < 11)) db.exec(readFileSync(m.path, 'utf8'));
  emails.forEach((e, i) => db.query('INSERT INTO account (id, email, created_at) VALUES (?1, ?2, ?3)').run(`acc_${i}`, e, 1000 + i));
  for (const m of files.filter((f) => f.n >= 11)) db.exec(readFileSync(m.path, 'utf8'));
  return db;
}

describe('canonical email backfill', () => {
  test('the migration agrees with the Rust vectors', () => {
    const db = withAccounts(vectors.cases.map((c) => c.email));
    const rows = db.query('SELECT email, email_canonical FROM account ORDER BY created_at').all() as { email: string; email_canonical: string }[];
    expect(rows.map((r) => [r.email, r.email_canonical])).toEqual(vectors.cases.map((c) => [c.email, c.canonical]));
  });

  test('the first account of a mailbox is found with the index', () => {
    const db = withAccounts(['a.b@gmail.com', 'ab+2@googlemail.com', 'x@mail.localhost']);
    const sql = sqlLiterals(join(ROOT, 'packages/identity/workers/auth/src/free_grants.rs'))
      .map((s) => s.sql)
      .find((s) => s.startsWith('SELECT id FROM account WHERE email_canonical'));
    expect(sql).toBeDefined();
    const first = db.query(sql!).get('ab@gmail.com') as { id: string };
    expect(first.id).toBe('acc_0');
    const plan = db.query(`EXPLAIN QUERY PLAN ${sql}`).all('ab@gmail.com') as { detail: string }[];
    expect(plan.map((p) => p.detail).join(' ')).toContain('account_email_canonical');
  });
});

describe('disposable domain list', () => {
  test('the vendored file passes the check', () => {
    const text = readFileSync(join(ROOT, 'packages/identity/core/data/disposable-domains.json'), 'utf8');
    expect(problems(text)).toEqual([]);
    expect(text.split('\n').length).toBeLessThan(1000);
  });

  test('the refresh keeps the list sorted, unique and free of mailbox providers', () => {
    const domains = parse('# comment\nB.example\na.example\n\nb.example\ngmail.com\n');
    expect(domains).toEqual(['a.example', 'b.example']);
    expect(problems(render(domains, '2026-12-07'))).toEqual([]);
    expect(() => parse('not a domain\n')).toThrow();
    const unsorted = render(['b.example', 'a.example'], '2026-12-07');
    expect(problems(unsorted)).toContain('domains are not sorted, unique and lower case');
  });
});
