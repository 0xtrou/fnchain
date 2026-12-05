# DEC-047 · LLM crawlers may index the public pages

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("Bật cho phép llm bots index các public pages em nhé")
- Supersedes: none
- Depends on: DEC-043 (zone settings in code), the SEO/GEO work (app/robots.ts, llms.txt)

## Decision
1. AI and LLM crawlers (GPTBot, OAI-SearchBot, ClaudeBot, Claude-SearchBot, PerplexityBot, Google-Extended and the like) may read every public page. Private paths stay disallowed by `packages/web/app/robots.ts` (`/app`, `/account`, `/api`, `/pay`, `/oauth`, `/auth`, `/signin`).
2. Cloudflare no longer blocks AI bots at the edge (`ai_bots_protection: disabled`) and no longer prepends its managed robots.txt (`is_robots_txt_managed: false`). The robots.txt the site serves is the one in `app/robots.ts`.
3. The settings live in `deploy/zone.json` (`bot_management`) and are applied with `bun scripts/zone.ts apply`.

## Consequences
- Found on 2026-12-05: the edge answered 403 to GPTBot, ClaudeBot and PerplexityBot, and the managed robots.txt disallowed them, against the site's own robots.txt.
- Applying needs a Cloudflare API token with Bot Management edit on the zone; the deploy token has Zone Settings only.
