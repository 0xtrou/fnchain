# MEM-027 · Cloudflare was blocking AI crawlers on snapfzz.com

- Date: 2026-12-05 (curl with crawler user agents; `https://snapfzz.com/robots.txt`).
- The zone answered 403 to GPTBot, ClaudeBot and PerplexityBot (Google-Extended got 200), and Cloudflare prepended its managed robots.txt, which disallows them and adds a `Content-Signal` line that Lighthouse reports as an unknown directive (SEO 92).
- Fix (DEC-047): `deploy/zone.json` `bot_management` sets `ai_bots_protection: disabled` and `is_robots_txt_managed: false`; `bun scripts/zone.ts apply` applies it.
- The deploy token returns "Authentication error" on `/zones/{id}/bot_management`: it needs Bot Management edit. The founder adds it (pending 2026-12-06).
- Check: `curl -A "Mozilla/5.0 (compatible; GPTBot/1.2)" -o /dev/null -w "%{http_code}" https://snapfzz.com/blog` must print 200.
- Related: DEC-043, DEC-047.
