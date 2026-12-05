# DEC-037 · Public site on snapfzz.com, signed-in product on platform.snapfzz.com

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-036 (the web origin only)
- Depends on: DEC-034, DEC-036

## Decision
The founder asked: "platform now for authed routes only including login page".

- **`snapfzz.com`** (`SNAPFZZ_SITE_ORIGIN`) serves the public site: landing, pricing, catalog, docs, blog and legal pages.
- **`platform.snapfzz.com`** (`SNAPFZZ_WEB_ORIGIN`, `WEB_ORIGIN` in identity and billing) serves the signed-in product and the pages around it: `/app`, `/account`, `/signin`, `/auth`, `/oauth`, `/pay`, and `/mock` in mock mode.
- One Worker, `snapfzz-web-web`, still serves all three hosts. Its middleware routes each path to its host:
  - a public page asked on `platform.` gets a 301 to `snapfzz.com`;
  - an app page asked on the apex gets a 301 to `platform.`;
  - `platform.snapfzz.com/` gets a 302 to `/app`;
  - `www.` goes to whichever host owns the path.
- Sign-in links, pay links and OAuth consent use `platform.snapfzz.com`. Error docs stay on `https://snapfzz.com/docs/errors/<code>`.

## Consequences
- Session cookies are set on `platform.snapfzz.com` only. Public pages do not know whether the visitor is signed in, so their "Sign in" and "Console" links go to the platform host.
- Dev sets no `SNAPFZZ_SITE_ORIGIN`, so one host serves every path.
