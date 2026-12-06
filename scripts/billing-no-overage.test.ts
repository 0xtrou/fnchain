// Plans and top-ups are prepaid (DEC-050): nothing is billed after the fact. A lapsed or
// renewed period must never create an invoice, and billing must not write overage anywhere.
import { expect, test } from 'bun:test';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const SRC = join(import.meta.dir, '..', 'packages/billing/workers/billing/src');
const FULFIL = readFileSync(join(SRC, 'fulfil.rs'), 'utf8');

/** The body of a Rust function, from its signature to the matching closing brace. */
function body(source: string, signature: string): string {
  const start = source.indexOf(signature);
  expect(start, signature).toBeGreaterThanOrEqual(0);
  let depth = 0;
  for (let i = source.indexOf('{', start); i < source.length; i++) {
    if (source[i] === '{') depth++;
    if (source[i] === '}' && --depth === 0) return source.slice(start, i + 1);
  }
  throw new Error(`unbalanced braces after ${signature}`);
}

test('a lapse or a period change creates no invoice', () => {
  const run = body(FULFIL, 'pub async fn run_period(');
  expect(run).toContain('"expiry"');
  expect(run).not.toContain('insert_invoice');
});

test('billing writes no overage invoice, ledger row or cap', () => {
  for (const f of readdirSync(SRC).filter((n) => n.endsWith('.rs'))) {
    const code = readFileSync(join(SRC, f), 'utf8').split('\n').filter((l) => !l.trim().startsWith('//'));
    const text = code.join('\n').toLowerCase();
    expect(text.includes('overage'), f).toBe(false);
    expect(text.includes('cap_credits'), f).toBe(false);
  }
});
