// Tests for scripts/check-sql-plans.ts: the checker must catch what it claims to catch.
import { Database } from 'bun:sqlite';
import { expect, test } from 'bun:test';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { migrationFiles, planOf, problemsOf, schemaProblems, sqlLiterals } from './check-sql-plans';

const db = (ddl: string): Database => {
  const d = new Database(':memory:');
  d.exec(ddl);
  return d;
};

test('a query without an index is a full scan', () => {
  const d = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT, b INTEGER)');
  const sql = 'SELECT id FROM t WHERE a = ?1';
  expect(problemsOf(sql, planOf(d, sql)).join()).toContain('full scan');
});

test('an index on the filter column removes the scan', () => {
  const d = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT, b INTEGER); CREATE INDEX t_a ON t(a)');
  const sql = 'SELECT id FROM t WHERE a = ?1';
  expect(problemsOf(sql, planOf(d, sql))).toEqual([]);
});

test('ORDER BY on a column the index does not end with needs a temp B-tree', () => {
  const d = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT, b INTEGER); CREATE INDEX t_a ON t(a, b)');
  const sql = 'SELECT id FROM t WHERE a = ?1 ORDER BY b DESC, id DESC LIMIT 10';
  expect(problemsOf(sql, planOf(d, sql)).join()).toContain('temp b-tree');
  const d2 = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT, b INTEGER); CREATE INDEX t_a ON t(a, b, id)');
  expect(problemsOf(sql, planOf(d2, sql))).toEqual([]);
});

test('a leading-wildcard LIKE is reported', () => {
  const d = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT); CREATE INDEX t_a ON t(a)');
  const sql = "SELECT id FROM t WHERE a LIKE '%x'";
  expect(problemsOf(sql, planOf(d, sql)).join()).toContain('LIKE');
});

test('an index that is a prefix of another is redundant', () => {
  const d = db('CREATE TABLE t (id TEXT PRIMARY KEY, a TEXT, b INTEGER); CREATE INDEX t_a ON t(a); CREATE INDEX t_ab ON t(a, b)');
  expect(schemaProblems(d).join()).toContain('redundant index t_a');
});

test('a foreign key column with no index is reported', () => {
  const d = db('CREATE TABLE p (id TEXT PRIMARY KEY); CREATE TABLE c (id TEXT PRIMARY KEY, p_id TEXT REFERENCES p(id))');
  expect(schemaProblems(d).join()).toContain('c.p_id');
});

test('SQL literals are found with line continuations, consts and format placeholders', () => {
  const dir = mkdtempSync(join(tmpdir(), 'sqlcheck-'));
  const file = join(dir, 'x.rs');
  writeFileSync(
    file,
    [
      'const COLS: &str = "id, a";',
      'fn f() {',
      '    let _ = format!("SELECT {COLS} FROM t WHERE a = ?1 \\',
      '                     ORDER BY id LIMIT 5");',
      '    let _ = "not sql";',
      '    let _ = \'"\';',
      '    let _ = "DELETE FROM t WHERE id = ?1";',
      '}',
      '#[cfg(test)]',
      'mod tests { const X: &str = "SELECT 1"; }',
    ].join('\n'),
  );
  const found = sqlLiterals(file).map((s) => s.sql);
  expect(found).toEqual(['SELECT id, a FROM t WHERE a = ?1 ORDER BY id LIMIT 5', 'DELETE FROM t WHERE id = ?1']);
});

test('migrations apply in number order and every domain has its own range', () => {
  const files = migrationFiles();
  const names = files.map((f) => f.name);
  expect(new Set(names).size).toBe(names.length);
  const numbers = files.map((f) => f.n);
  expect(numbers).toEqual([...numbers].sort((a, b) => a - b));
  // Within a domain, numbers are unique, so two migrations never share a ledger slot.
  const seen = new Set<string>();
  for (const f of files) {
    const key = `${f.name.split('/')[0]}:${f.n}`;
    expect(seen.has(key)).toBe(false);
    seen.add(key);
  }
});
