import { describe, expect, test } from 'bun:test';
import { readFileSync, readdirSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { productionProblems } from './deploy-guard';

const ROOT = resolve(import.meta.dir, '..');

describe('deploy guard (M1)', () => {
  test('a production Worker passes', () => {
    expect(productionProblems('w', { ENVIRONMENT: 'production', WEB_ORIGIN: 'https://x' }, ['INTERNAL_SECRET'], '[vars]\nA = "b"\n')).toEqual([]);
  });

  test('ENVIRONMENT must be production', () => {
    expect(productionProblems('w', {}, [], '')).toHaveLength(1);
    expect(productionProblems('w', { ENVIRONMENT: 'dev' }, [], '')).toHaveLength(1);
    expect(productionProblems('w', { ENVIRONMENT: 'staging' }, [], '')).toHaveLength(1);
  });

  test('DEV_ variables and secrets are refused', () => {
    expect(productionProblems('w', { ENVIRONMENT: 'production', DEV_MODE: '1' }, [], '')[0]).toContain('DEV_MODE');
    expect(productionProblems('w', { ENVIRONMENT: 'production' }, ['DEV_PAYMENTS'], '')[0]).toContain('DEV_PAYMENTS');
  });

  test('the toml may not bring dev settings along', () => {
    const toml = '[vars]\nDEV_MODE = "1"\nENVIRONMENT = "dev"\n\n[observability]\nDEV_X = "1"\n';
    const p = productionProblems('w', { ENVIRONMENT: 'production' }, [], toml);
    expect(p).toHaveLength(2);
    expect(p.join()).toContain('DEV_MODE');
    expect(p.join()).toContain('ENVIRONMENT = dev');
  });

  test('deploy/production.json is production-safe and no worker toml defaults to dev', () => {
    const cfg = JSON.parse(readFileSync(join(ROOT, 'deploy/production.json'), 'utf8'));
    for (const w of cfg.workers) {
      const toml = readFileSync(join(ROOT, w.dir, 'wrangler.toml'), 'utf8');
      expect(productionProblems(w.name, w.vars, w.secrets ?? [], toml)).toEqual([]);
      expect(toml).not.toMatch(/^ENVIRONMENT\s*=\s*"dev"/m);
    }
  });

  test('every Worker with a wrangler.toml under packages has no dev default', () => {
    const pkgs = join(ROOT, 'packages');
    for (const p of readdirSync(pkgs)) {
      const workers = join(pkgs, p, 'workers');
      let names: string[] = [];
      try {
        names = readdirSync(workers);
      } catch {
        continue;
      }
      for (const n of names) {
        let toml = '';
        try {
          toml = readFileSync(join(workers, n, 'wrangler.toml'), 'utf8');
        } catch {
          continue;
        }
        expect(`${p}/${n}: ${toml}`).not.toMatch(/ENVIRONMENT\s*=\s*"dev"/);
        expect(`${p}/${n}: ${toml}`).not.toMatch(/DEV_[A-Z_]+\s*=/);
      }
    }
  });
});
