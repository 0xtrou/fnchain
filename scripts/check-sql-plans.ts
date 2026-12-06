// D1 index check (performance-and-indexes.md). It builds the schema from every
// packages/*/migrations/*.sql in the order scripts/dev.ts and scripts/deploy.ts
// apply them, pulls every SQL statement out of the Rust sources, runs
// EXPLAIN QUERY PLAN on each and fails on:
//   - a full table scan,
//   - a temp B-tree for ORDER BY, GROUP BY or DISTINCT,
//   - an ON CONFLICT target without a matching unique index (SQLite refuses to prepare it),
//   - an index that is a leading prefix of another index on the same table,
//   - a foreign key column that no index starts with.
// Statements that are allowed to scan are listed in ALLOW below, each with a reason.
//
// Usage:
//   bun scripts/check-sql-plans.ts                 check (release gate)
//   bun scripts/check-sql-plans.ts --report        print the query inventory as a markdown table
//   bun scripts/check-sql-plans.ts --report --skip=0101_a.sql,0201_b.sql   plans without those migrations
import { Database } from 'bun:sqlite';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative } from 'node:path';

const ROOT = process.env.SQL_CHECK_ROOT ?? join(import.meta.dir, '..');
const args = process.argv.slice(2);
const report = args.includes('--report');
const skip = new Set((args.find((a) => a.startsWith('--skip='))?.slice(7) ?? '').split(',').filter(Boolean));

/** Every domain's migrations in number order (the order scripts/dev.ts and deploy.ts use). */
export function migrationFiles(): { n: number; name: string; path: string }[] {
  const files: { n: number; name: string; path: string }[] = [];
  const pkgs = join(ROOT, 'packages');
  for (const p of readdirSync(pkgs)) {
    const dir = join(pkgs, p, 'migrations');
    if (!existsSync(dir)) continue;
    for (const f of readdirSync(dir)) {
      const m = /^(\d+)_.*\.sql$/.exec(f);
      if (m) files.push({ n: Number(m[1]), name: `${p}/${f}`, path: join(dir, f) });
    }
  }
  return files.sort((a, b) => a.n - b.n || a.name.localeCompare(b.name));
}

export type Stmt = { file: string; line: number; sql: string };

/** Walk a Rust file and return its string literals that start like a SQL statement. */
export function sqlLiterals(path: string): Stmt[] {
  const whole = readFileSync(path, 'utf8');
  // Unit tests build SQL on purpose; only the code above them runs in production.
  const testsAt = whole.indexOf('#[cfg(test)]');
  const text = testsAt < 0 ? whole : whole.slice(0, testsAt);
  const out: Stmt[] = [];
  const consts = new Map<string, string>();
  let i = 0;
  let line = 1;
  const rel = relative(ROOT, path);
  while (i < text.length) {
    const c = text[i]!;
    if (c === '\n') { line++; i++; continue; }
    if (c === '/' && text[i + 1] === '/') { while (i < text.length && text[i] !== '\n') i++; continue; }
    if (c === '/' && text[i + 1] === '*') {
      const end = text.indexOf('*/', i + 2);
      const stop = end < 0 ? text.length : end + 2;
      for (let k = i; k < stop; k++) if (text[k] === '\n') line++;
      i = stop;
      continue;
    }
    if (c === "'") {
      if (text[i + 1] === '\\') { i = text.indexOf("'", i + 2) + 1; continue; }
      if (text[i + 2] === "'") { i += 3; continue; }
      i++;
      continue;
    }
    if (c !== '"') { i++; continue; }
    const startLine = line;
    const before = text.slice(Math.max(0, i - 120), i);
    let s = '';
    i++;
    while (i < text.length && text[i] !== '"') {
      if (text[i] === '\\') {
        const n = text[i + 1]!;
        if (n === '\n') { line++; i += 2; while (/\s/.test(text[i] ?? '')) { if (text[i] === '\n') line++; i++; } continue; }
        s += n === 'n' ? ' ' : n;
        i += 2;
        continue;
      }
      if (text[i] === '\n') line++;
      s += text[i];
      i++;
    }
    i++;
    const name = /const\s+(\w+)\s*:\s*&str\s*=\s*$/.exec(before)?.[1];
    if (name) consts.set(name, s);
    if (/^\s*(SELECT|INSERT|UPDATE|DELETE|CREATE)\b/.test(s)) {
      const sql = s.replace(/\{\{/g, '\u0001').replace(/\}\}/g, '\u0002')
        .replace(/\{(\w+)\}/g, (_m, k: string) => consts.get(k) ?? `{${k}}`)
        .replace(/\u0001/g, '{').replace(/\u0002/g, '}');
      out.push({ file: rel, line: startLine, sql: sql.replace(/\s+/g, ' ').trim() });
    }
  }
  return out;
}

function rustFiles(dir: string, acc: string[] = []): string[] {
  for (const e of readdirSync(dir)) {
    if (e === 'target' || e === 'node_modules' || e === 'tests' || e === 'generated') continue;
    const p = join(dir, e);
    if (statSync(p).isDirectory()) rustFiles(p, acc);
    else if (e.endsWith('.rs')) acc.push(p);
  }
  return acc;
}

/** The AccountDO's own SQLite (one per account) is not D1: its tables come from do_account.rs. */
const DO_FILE = 'packages/billing/workers/account/src/do_account.rs';
/** The AccountDO's other files (`do_account/*.rs`) share its SQLite. */
const DO_DIR = 'packages/billing/workers/account/src/do_account/';
/** D1 tables the AccountDO also writes; statements naming them run on D1. */
const DO_D1_TABLES = /\b(credit_ledger|jackpot_pot|jackpot_spin)\b/;
const inDo = (file: string) => file === DO_FILE || file.startsWith(DO_DIR);

/**
 * Statements built from parts at run time, so they have no single text to explain. Each is covered by
 * unit tests of the builder and a plan check of the shapes it produces (see the reason).
 */
const DYNAMIC: { match: string; reason: string }[] = [
  { match: 'SELECT {select} FROM usage_call WHERE {}{tail}', reason: 'audit log filters (packages/usage/core/src/logs.rs): fixed text, numbered parameters, always account_id = ?1 and ts >= ?2, which usage_call_account_time serves' },
  { match: 'SELECT {TICKET_COLS} FROM feedback WHERE id = ?', reason: 'one ticket by primary key (packages/feedback/workers/feedback/src/tickets.rs); {TICKET_COLS} is a constant column list' },
  { match: 'FROM feedback WHERE {} ORDER BY {col} {dir}, id {dir} LIMIT ?', reason: 'ticket list (packages/feedback/core/src/tickets.rs): the account list is served by feedback_account_recent (account_id, last_message_at, id), the team sync by feedback_updated (updated_at, id)' },
  { match: 'SELECT {col} AS key, COUNT(*) AS n FROM feedback WHERE {} GROUP BY {col}', reason: 'ticket facet counts (packages/feedback/core/src/tickets.rs): always account_id = ?, served by feedback_account_recent; groups are a handful of statuses or kinds' },
];

/**
 * Problems that are accepted, keyed by a fragment of the SQL and the kind of problem.
 * Each needs a reason: the table is bounded and tiny, or the temp B-tree only holds the groups.
 */
const ALLOW: { match: string; kind: RegExp; reason: string }[] = [
  { match: 'FROM usage_hour WHERE credits != flushed_credits', kind: /full scan/, reason: 'AccountDO table, at most about 50 rows (two days of hours), read once per flush alarm' },
  { match: 'FROM usage_minute WHERE account_id = ?1 AND mode = ?2 AND minute >= ?3 GROUP BY', kind: /temp b-tree/, reason: 'dashboard read, not per API call: rows come from the covering index range, the B-tree holds one entry per day, API or key' },
  { match: "FROM usage_minute WHERE account_id = ?1 AND mode = 'live' AND minute >= ?2", kind: /temp b-tree/, reason: 'connections list, dashboard only: the B-tree holds one entry per connection' },
  { match: 'FROM usage_call WHERE account_id = ?1 AND mode = ?2 AND ts >= ?3', kind: /temp b-tree/, reason: 'indexer recompute of one minute cell: the B-tree holds one entry per API and key seen in that minute' },
  { match: 'NOT EXISTS (SELECT 1 FROM webhook_event w', kind: /correlated/, reason: 'a primary key probe per candidate row, run by the 15 minute job' },
];

/**
 * Foreign key columns no index starts with. The parent rows (account, agent_grant) are never
 * deleted and these columns are never looked up; the rows leave by their expiry index.
 */
const FK_ALLOW = new Set(['session.account_id', 'oauth_code.grant_id', 'passkey_challenge.account_id']);

/**
 * Plans the hot statements must have: a fragment of the SQL and what its plan must contain.
 * This catches an index that is used for part of the WHERE only (e.g. the account but not the time).
 */
const EXPECT: { match: string; plan: RegExp; why: string }[] = [
  { match: 'FROM api_key k JOIN account a ON a.id = k.account_id WHERE k.hash', plan: /SEARCH k USING INDEX sqlite_autoindex_api_key_\d \(hash=\?\)/, why: 'key lookup on a cache miss' },
  { match: 'FROM session s JOIN account a', plan: /SEARCH s USING INDEX sqlite_autoindex_session_1 \(id=\?\)/, why: 'every dashboard request' },
  { match: 'FROM oauth_token t JOIN agent_grant g ON g.id = t.grant_id JOIN account a ON a.id = g.account_id WHERE t.access_hash', plan: /SEARCH t USING INDEX sqlite_autoindex_oauth_token_\d \(access_hash=\?\)/, why: 'token lookup on a cache miss' },
  { match: 'FROM usage_call WHERE account_id = ?1 AND mode = ?2 AND ts >= ?3', plan: /usage_call_recent \(account_id=\? AND mode=\? AND ts>\? AND ts<\?\)/, why: 'indexer recompute reads one minute, not the account history' },
  { match: 'FROM usage_call WHERE account_id = ?1 AND mode = ?2 ORDER BY ts DESC', plan: /USING (COVERING )?INDEX usage_call_recent \(account_id=\? AND mode=\?\)/, why: 'recent calls stop after the limit' },
  { match: 'FROM usage_minute WHERE account_id = ?1 AND mode = ?2 AND minute >= ?3 GROUP BY api_id', plan: /COVERING INDEX usage_minute_window \(account_id=\? AND mode=\? AND minute>\?\)/, why: 'dashboard aggregates read only the time window' },
  { match: 'FROM billing_order WHERE account_id = ?1 ORDER BY', plan: /billing_order_account_time \(account_id=\?\)/, why: 'order list' },
  { match: 'FROM credit_ledger WHERE account_id = ?1 ORDER BY id DESC', plan: /credit_ledger_account_id \(account_id=\?\)/, why: 'ledger list' },
  { match: 'FROM admin_outbox WHERE delivered_at IS NULL', plan: /admin_outbox_pending \(next_attempt_at<\?\)/, why: 'outbox flush after billing requests' },
  { match: 'FROM subscription WHERE period_end <= ?1', plan: /subscription_period \(period_end<\?\)/, why: 'period job' },
  { match: 'FROM draw WHERE account_id = ?1 AND applied = 0', plan: /draw_unapplied \(account_id=\?\)/, why: 'draw effect sweep' },
  { match: 'FROM billing_order WHERE updated_at > ?1', plan: /billing_order_updated/, why: 'Odoo order feed' },
  { match: 'DELETE FROM webhook_event WHERE id IN', plan: /webhook_event_provider_received \(received_at<\?\)/, why: 'webhook id cleanup' },
  { match: 'DELETE FROM admin_outbox WHERE id IN', plan: /admin_outbox_delivered \(delivered_at>\? AND delivered_at<\?\)/, why: 'outbox cleanup' },
  { match: 'DELETE FROM session WHERE id IN', plan: /session_expires \(expires_at<\?\)/, why: 'session cleanup' },
  { match: 'DELETE FROM magic_link WHERE hash IN', plan: /magic_link_expires \(expires_at<\?\)/, why: 'magic link cleanup' },
  { match: 'DELETE FROM oauth_code WHERE hash IN', plan: /oauth_code_expires \(expires_at<\?\)/, why: 'oauth code cleanup' },
  { match: 'DELETE FROM oauth_token WHERE id IN', plan: /oauth_token_refresh_expires \(refresh_expires_at<\?\)/, why: 'oauth token cleanup' },
  { match: 'DELETE FROM usage_minute WHERE', plan: /usage_minute_window \(account_id=\? AND mode=\? AND minute<\?\)/, why: 'usage minute retention' },
  { match: 'DELETE FROM usage_call WHERE event_id IN', plan: /usage_call_ts \(ts<\?\)/, why: 'raw call retention' },
  { match: 'FROM feedback WHERE created_at < ?1', plan: /feedback_time/, why: 'admin feedback list' },
  { match: 'FROM feedback WHERE account_id = ?1', plan: /feedback_account_time \(account_id=\? AND created_at<\?\)/, why: 'account feedback list' },
];

type Plan = { id: number; parent: number; detail: string };
type Row = { stmt: Stmt; plan: Plan[]; problems: string[]; error?: string; scope: 'd1' | 'do' };

export function planOf(db: Database, sql: string): Plan[] {
  return db.query(`EXPLAIN QUERY PLAN ${sql}`).all() as Plan[];
}

export function problemsOf(sql: string, plan: Plan[]): string[] {
  const p: string[] = [];
  for (const r of plan) {
    const d = r.detail;
    if (/^SCAN /.test(d) && !/USING (COVERING )?INDEX/.test(d) && !/^SCAN (CONSTANT|\d)/.test(d)) p.push(`full scan: ${d}`);
    if (/USE TEMP B-TREE/.test(d)) p.push(`temp b-tree: ${d}`);
    if (/CORRELATED/.test(d)) p.push(`correlated subquery: ${d}`);
  }
  if (/\bLIKE\s+'%/i.test(sql)) p.push('leading wildcard LIKE');
  return p;
}

/** Schema-wide checks that are not about one statement. */
export function schemaProblems(db: Database): string[] {
  const out: string[] = [];
  const tables = (db.query("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'").all() as { name: string }[]).map((t) => t.name);
  for (const t of tables) {
    const idx = (db.query(`PRAGMA index_list('${t}')`).all() as { name: string; unique: number; origin: string; partial: number }[]).map((ix) => ({
      ...ix,
      cols: (db.query(`PRAGMA index_info('${ix.name}')`).all() as { name: string }[]).map((c) => c.name),
    }));
    // The rowid table's integer primary key has no index entry; a TEXT primary key does.
    for (const a of idx) {
      for (const b of idx) {
        if (a === b || a.cols.length > b.cols.length) continue;
        const prefix = a.cols.every((c, k) => b.cols[k] === c);
        if (!prefix) continue;
        if (a.cols.length === b.cols.length && a.name > b.name) continue;
        if (a.unique && a.cols.length < b.cols.length) continue; // a unique index is a constraint, not just a lookup path
        if (a.unique && a.partial === 0 && b.partial === 1) continue;
        if (a.partial !== b.partial) continue; // partial and full are different covers
        out.push(`redundant index ${a.name}(${a.cols.join(', ')}) on ${t}: ${b.name}(${b.cols.join(', ')}) already starts with it`);
      }
    }
    const fks = db.query(`PRAGMA foreign_key_list('${t}')`).all() as { from: string }[];
    for (const fk of fks) {
      const lead = idx.some((ix) => ix.cols[0] === fk.from);
      const pk = (db.query(`PRAGMA table_info('${t}')`).all() as { name: string; pk: number }[]).some((c) => c.name === fk.from && c.pk === 1);
      if (!lead && !pk && !FK_ALLOW.has(`${t}.${fk.from}`)) out.push(`foreign key column ${t}.${fk.from} has no index that starts with it`);
    }
  }
  return out;
}

function main(): void {
  const d1 = new Database(':memory:');
  for (const m of migrationFiles()) {
    if (skip.has(m.name.split('/')[1]!)) continue;
    try {
      d1.exec(readFileSync(m.path, 'utf8'));
    } catch (e) {
      console.error(`migration ${m.name} failed: ${(e as Error).message}`);
      process.exit(1);
    }
  }
  const dosql = new Database(':memory:');
  const stmts = rustFiles(join(ROOT, 'packages')).flatMap(sqlLiterals);
  for (const s of stmts) if (s.file === DO_FILE && /^CREATE\b/.test(s.sql)) dosql.exec(s.sql);

  const rows: Row[] = [];
  for (const stmt of stmts) {
    if (/^CREATE\b/.test(stmt.sql)) continue;
    const scope = inDo(stmt.file) && !DO_D1_TABLES.test(stmt.sql) ? 'do' : 'd1';
    if (/\{\w+\}/.test(stmt.sql)) {
      if (DYNAMIC.some((d) => stmt.sql.includes(d.match))) continue;
      rows.push({ stmt, plan: [], problems: [`unresolved placeholder in ${stmt.sql.slice(0, 80)}`], scope });
      continue;
    }
    try {
      const plan = planOf(scope === 'do' ? dosql : d1, stmt.sql);
      const problems = problemsOf(stmt.sql, plan).filter((p) => !ALLOW.some((a) => stmt.sql.includes(a.match) && a.kind.test(p)));
      const text = plan.map((r) => r.detail).join('\n');
      for (const e of EXPECT) {
        if (stmt.sql.includes(e.match) && !e.plan.test(text)) problems.push(`plan for "${e.why}" must match ${e.plan}, got: ${plan.map((r) => r.detail).join('; ')}`);
      }
      rows.push({ stmt, plan, problems, scope });
    } catch (e) {
      rows.push({ stmt, plan: [], problems: [`does not prepare: ${(e as Error).message}`], error: (e as Error).message, scope });
    }
  }

  if (report) {
    console.log('| Statement | Location | Plan |');
    console.log('|---|---|---|');
    for (const r of rows) {
      const plan = r.plan.map((p) => p.detail).join('; ').replace(/\|/g, '/');
      const sql = r.stmt.sql.length > 110 ? `${r.stmt.sql.slice(0, 107)}...` : r.stmt.sql;
      console.log(`| \`${sql.replace(/\|/g, '/')}\` | ${r.stmt.file.replace('packages/', '')}:${r.stmt.line} | ${plan || r.problems.join('; ')} |`);
    }
    return;
  }

  const failures: string[] = [];
  for (const r of rows) {
    for (const p of r.problems) failures.push(`${r.stmt.file}:${r.stmt.line}: ${p}\n      ${r.stmt.sql.slice(0, 160)}`);
  }
  for (const p of schemaProblems(d1)) failures.push(`schema: ${p}`);
  if (rows.length < 100) failures.push(`only ${rows.length} statements found; the extractor lost track of the sources`);
  if (failures.length > 0) {
    console.error(`SQL plan check: ${failures.length} problem(s)`);
    for (const f of failures) console.error(`  ${f}`);
    process.exit(1);
  }
  console.log(`SQL plan check: ${rows.length} statements use an index (${rows.filter((r) => r.scope === 'do').length} in the AccountDO)`);
}

if (import.meta.main) main();
