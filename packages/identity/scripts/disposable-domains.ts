// Refresh the vendored list of disposable email domains (DEC-072). Identity reads it at build
// time (`fnchain_identity_core::free_grants`): an account at one of these domains can sign in and
// buy, but gets no free test credits and cannot spin the free jackpot.
//
//   bun run identity:disposable           download the list and rewrite the JSON
//   bun run identity:disposable --check   check the JSON offline (sorted, unique, count)
//
// Source: the disposable-email-domains project (CC0-1.0), one domain per line. Then rebuild and
// deploy fnchain-identity-auth.
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

export const SOURCE =
  'https://raw.githubusercontent.com/disposable-email-domains/disposable-email-domains/main/disposable_email_blocklist.conf';
const FILE = join(import.meta.dir, '..', 'core', 'data', 'disposable-domains.json');
/** Domains per line, so the file stays under the 1,000-line rule (ADR-021). */
const PER_LINE = 16;
/** Mailbox providers that must never be on the list, whatever the source says. */
const NEVER = ['gmail.com', 'googlemail.com', 'outlook.com', 'hotmail.com', 'icloud.com', 'proton.me', 'yahoo.com'];

type List = { $comment: string; source: string; license: string; fetched_at: string; count: number; domains: string[] };

const DOMAIN = /^[a-z0-9](?:[a-z0-9-]*[a-z0-9])?(?:\.[a-z0-9](?:[a-z0-9-]*[a-z0-9])?)+$/;

/** The lines of the source as a sorted, unique list of domains. */
export function parse(text: string): string[] {
  const out = new Set<string>();
  for (const raw of text.split('\n')) {
    const d = raw.trim().toLowerCase();
    if (!d || d.startsWith('#')) continue;
    if (!DOMAIN.test(d)) throw new Error(`not a domain: ${JSON.stringify(raw)}`);
    if (!NEVER.includes(d)) out.add(d);
  }
  return [...out].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0));
}

/** The JSON text: the header fields, then the domains, `PER_LINE` to a line. */
export function render(domains: string[], fetchedAt: string): string {
  const head: Omit<List, 'domains'> = {
    $comment: 'Disposable email domains. Written by packages/identity/scripts/disposable-domains.ts; do not edit by hand.',
    source: SOURCE,
    license: 'CC0-1.0',
    fetched_at: fetchedAt,
    count: domains.length,
  };
  const lines: string[] = [];
  for (let i = 0; i < domains.length; i += PER_LINE) {
    lines.push('    ' + domains.slice(i, i + PER_LINE).map((d) => JSON.stringify(d)).join(', '));
  }
  const fields = Object.entries(head).map(([k, v]) => `  ${JSON.stringify(k)}: ${JSON.stringify(v)},`);
  return `{\n${fields.join('\n')}\n  "domains": [\n${lines.join(',\n')}\n  ]\n}\n`;
}

/** Problems with a written file; empty when it is good. */
export function problems(text: string): string[] {
  const l = JSON.parse(text) as List;
  const out: string[] = [];
  if (l.source !== SOURCE) out.push('source is not the disposable-email-domains list');
  if (!/^\d{4}-\d{2}-\d{2}$/.test(l.fetched_at)) out.push('fetched_at is not a date');
  if (l.count !== l.domains.length) out.push(`count ${l.count} but ${l.domains.length} domains`);
  const sorted = parse(l.domains.join('\n'));
  if (sorted.join('\n') !== l.domains.join('\n')) out.push('domains are not sorted, unique and lower case');
  for (const d of NEVER) if (l.domains.includes(d)) out.push(`${d} must not be listed`);
  return out;
}

if (import.meta.main) {
  if (process.argv.includes('--check')) {
    const p = problems(readFileSync(FILE, 'utf8'));
    if (p.length > 0) {
      console.error(p.join('\n'));
      process.exit(1);
    }
    console.log('disposable-domains.json: ok');
  } else {
    const res = await fetch(SOURCE);
    if (!res.ok) throw new Error(`${SOURCE}: ${res.status}`);
    const domains = parse(await res.text());
    if (domains.length < 1000) throw new Error(`only ${domains.length} domains; refusing to shrink the list`);
    writeFileSync(FILE, render(domains, new Date().toISOString().slice(0, 10)));
    console.log(`disposable-domains.json: ${domains.length} domains`);
  }
}
