# fnchain_theme

Makes the Odoo back office look like the Fnchain site and console. Light only: Odoo Community 19 has no dark mode. It changes styles, fonts and images, and adds no models or views.

## What it changes
- Brand colors: primary is ink `#0A0A0A` (dark primary buttons), lime `#C8F031` is the accent (focus ring, active tab underline, text selection). Greys, borders (`#EAEAEA`) and status colors (ok `#15803D`, bad `#B91C1C`, warn `#A16207`) come from `packages/design-system/canvas/site.css`.
- Shape: 8px buttons and inputs, 12px cards, 1px borders.
- Fonts: Geist and Geist Mono (SIL OFL 1.1, license text in `static/src/fonts/`). Weights bundled: Geist 400, 500, 600, 700 and Geist Mono 400, 500.
- Navbar: white with a bottom border and the Fnchain mark at the left.
- Sign-in page: centered white card on `#FAFAFA`, Fnchain lockup above, heading "Sign in", the "Powered by Odoo" link hidden. Done with CSS on the stock `web.login_layout` markup.
- Browser title "Fnchain Admin" and the Fnchain favicon after login (`static/src/js/branding.js`, a small patch of `WebClient`).
- Addon icon in the Apps list (`static/description/icon.png`).

## Files
```
static/src/scss/primary_variables.scss   tokens and Odoo variables (loaded first)
static/src/scss/fonts.scss               @font-face for Geist
static/src/scss/backend.scss             navbar, buttons, cards, lists
static/src/scss/login.scss               sign-in page
static/src/js/branding.js                title and favicon
static/src/img/  static/src/fonts/       copies of packages/design-system/brand and the geist package
```

## Adjust tokens
Edit the `$fnchain-*` variables at the top of `primary_variables.scss` (and the same names at the top of `backend.scss` and `login.scss`), then upgrade the addon and hard-refresh the browser:

```bash
docker compose exec odoo odoo -d <db> -u fnchain_theme --stop-after-init
```

If styles look stale, delete the compiled bundles (Settings, Technical, Attachments, filter `web.assets`) or run Odoo once with `--dev=assets`.

## Status
Written without a running Odoo. Install it on a test database and check the navbar and sign-in page.

## Known limits
- The favicon on the sign-in page stays Odoo's, because changing it needs a patch of the core `web.layout` template.
- App icons in the apps menu come from each app's own `web_icon`. This addon only rounds and outlines them. To give a Fnchain app its own icon, set `web_icon` on its root menu in that addon.
- Fonts are loaded from the addon, so the first load fetches about 300 KB of woff2.
