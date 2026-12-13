import { describe, expect, test } from 'bun:test';
import { readFileSync } from 'node:fs';
import { EXAMPLE_CONFIG, configProblems, deployedVars } from './deploy-config';

const example = JSON.parse(readFileSync(EXAMPLE_CONFIG, 'utf8'));

describe('deploy config (ADR-054)', () => {
  test('the example cannot be deployed as it is: every YOUR_DOMAIN and placeholder is reported', () => {
    const p = configProblems(example);
    expect(p.some((x) => x.startsWith('zone:'))).toBe(true);
    expect(p.some((x) => x.includes('fnchain-core'))).toBe(true);
    expect(p.some((x) => x.includes('fnchain-gateway-gateway: domain'))).toBe(true);
    expect(p.some((x) => x.includes('NEXT_PUBLIC_FNCHAIN_SITE_URL'))).toBe(true);
  });
  test('a filled-in config passes, and empty optional origins are allowed', () => {
    const filled = JSON.parse(JSON.stringify(example).replaceAll('YOUR_DOMAIN', 'chain.localhost').replace(/<[a-z0-9-]+>/g, 'id123'));
    expect(configProblems(filled)).toEqual([]);
  });
  test('an empty required origin is refused', () => {
    const filled = JSON.parse(JSON.stringify(example).replaceAll('YOUR_DOMAIN', 'chain.localhost').replace(/<[a-z0-9-]+>/g, 'id123'));
    filled.web.vars.NEXT_PUBLIC_FNCHAIN_SITE_URL = '';
    expect(configProblems(filled)).toEqual(['fnchain-web-web: NEXT_PUBLIC_FNCHAIN_SITE_URL is empty; set it to your own origin']);
  });
  test('empty values are not deployed', () => {
    expect(deployedVars({ A: 'x', ENGINE_HOST_ORIGIN: '', B: ' ' })).toEqual({ A: 'x' });
  });
});
