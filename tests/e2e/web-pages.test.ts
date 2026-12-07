// Every public and app page renders without console errors, at desktop and phone width, with no
// horizontal scroll. Needs the whole stack with the web app (`bun run dev:stack --detach`).
// Screenshots go to SNAPFZZ_E2E_SHOTS (default: the OS temp dir).
import { randomBytes } from 'node:crypto';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, test } from 'bun:test';
import { type Browser, chromium } from 'playwright';

const WEB = 'http://127.0.0.1:3000';
const IDENTITY = 'http://127.0.0.1:8788';
const SHOTS = process.env.SNAPFZZ_E2E_SHOTS ?? join(tmpdir(), 'snapfzz-e2e-shots');
const up = await fetch(`${WEB}/`, { signal: AbortSignal.timeout(2000) }).then((r) => r.status < 500).catch(() => false);

const PUBLIC = ['/', '/pricing', '/docs', '/docs/http', '/docs/cli', '/docs/mcp', '/docs/errors', '/catalog', '/jackpot', '/blog', '/signin'];
const APP = ['/app', '/app/keys', '/app/billing', '/app/usage', '/app/logs', '/app/draws', '/app/benefits', '/app/connections', '/app/approvals', '/app/feedback', '/account/security', '/account/preferences'];
const VIEWPORTS = [{ name: 'desktop', width: 1280, height: 900 }, { name: 'phone', width: 390, height: 844 }];

/** Console noise that is not ours: the Turnstile widget and dev-only HMR chatter. */
const ignorable = (t: string) => /turnstile|challenges\.cloudflare|favicon|HMR|Download the React DevTools|\[Fast Refresh\]/i.test(t);

describe.skipIf(!up)('web pages render clean', () => {
  let browser: Browser;
  let session = '';
  beforeAll(async () => {
    mkdirSync(SHOTS, { recursive: true });
    browser = await chromium.launch();
    const b = randomBytes(32).toString('hex');
    const email = `pages-${Date.now()}-${randomBytes(3).toString('hex')}@example.test`;
    const link = await (await fetch(`${IDENTITY}/v1/auth/magic-link`, { method: 'POST', headers: { 'content-type': 'application/json', 'CF-Connecting-IP': `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}` }, body: JSON.stringify({ email, next: '/app', browser: b, turnstile: 'dev' }) })).json();
    const token = new URL(link.dev_link).searchParams.get('token');
    const v = await (await fetch(`${IDENTITY}/v1/auth/verify`, { method: 'POST', headers: { 'content-type': 'application/json', 'CF-Connecting-IP': `198.18.${Math.floor(Math.random() * 250)}.${1 + Math.floor(Math.random() * 250)}` }, body: JSON.stringify({ token, browser: b }) })).json();
    session = v.session_token as string;
  }, 60_000);
  afterAll(async () => {
    await browser?.close();
  });

  for (const vp of VIEWPORTS) {
    for (const path of [...PUBLIC, ...APP]) {
      test(`${path} at ${vp.name}`, async () => {
        const ctx = await browser.newContext({ viewport: { width: vp.width, height: vp.height } });
        if (path.startsWith('/app') || path.startsWith('/account')) {
          await ctx.addCookies([{ name: 'snapfzz_session', value: session, url: WEB }]);
        }
        const page = await ctx.newPage();
        const problems: string[] = [];
        page.on('console', (m) => {
          if (m.type() === 'error' && !ignorable(m.text())) problems.push(`console: ${m.text()}`);
        });
        page.on('pageerror', (e) => problems.push(`pageerror: ${e.message}`));
        const res = await page.goto(`${WEB}${path}`, { waitUntil: 'networkidle', timeout: 60_000 });
        expect(res?.status() ?? 0).toBeLessThan(400);
        const overflow = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
        await page.screenshot({ path: join(SHOTS, `${vp.name}${path.replace(/\//g, '_') || '_home'}.png`), fullPage: true });
        await ctx.close();
        expect(problems).toEqual([]);
        expect(overflow).toBeLessThanOrEqual(1);
      }, 90_000);
    }
  }

  test('/status redirects for good to the UptimeRobot page (DEC-074)', async () => {
    const res = await fetch(`${WEB}/status`, { redirect: 'manual' });
    expect(res.status).toBe(308);
    expect(res.headers.get('location')).toBe('https://stats.uptimerobot.com/xfs3ddVM46');
  });
});
