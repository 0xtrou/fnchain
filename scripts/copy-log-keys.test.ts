import { describe, expect, test } from 'bun:test';
import { accountSlug, plan, slugMap } from './copy-log-keys';

describe('copy-log-keys (DEC-066)', () => {
  test('slug follows the old Rust rule', () => {
    expect(accountSlug('acc_9fK2xQ')).toBe('acc-9fk2xq');
    expect(accountSlug('__Acc..1__')).toBe('acc-1');
    expect(accountSlug('___')).toBe('unknown');
  });

  test('an old key maps to the account id folder, keeping the id case', () => {
    const { map, ambiguous } = slugMap(['acc_9fK2xQ']);
    expect(plan('audit/acc-9fk2xq/2026/12/05/req_abc.json', map, ambiguous)).toEqual({
      from: 'audit/acc-9fk2xq/2026/12/05/req_abc.json',
      to: 'acc_9fK2xQ/2026/12/05/req_abc.json',
    });
  });

  test('unknown, ambiguous and foreign keys are skipped, never guessed', () => {
    const { map, ambiguous } = slugMap(['acc_AB', 'acc_ab', 'acc_ok']);
    expect([...ambiguous]).toEqual(['acc-ab']);
    expect(plan('audit/acc-ab/2026/12/05/r.json', map, ambiguous)).toMatchObject({ skip: 'ambiguous-account' });
    expect(plan('audit/acc-zz/2026/12/05/r.json', map, ambiguous)).toMatchObject({ skip: 'unknown-account' });
    expect(plan('raw/2026/12/05/00/x.ndjson', map, ambiguous)).toMatchObject({ skip: 'not-an-audit-key' });
    expect(plan('audit/acc-ok/2026/12/05/../x.json', map, ambiguous)).toMatchObject({ skip: 'not-an-audit-key' });
  });
});
