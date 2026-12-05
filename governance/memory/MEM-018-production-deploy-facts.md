# MEM-018 · Production deploy facts (Cloudflare and Resend)

- Date: 2026-12-05.
- Source: production deploys to gumpbox.com and then snapfzz.com with `scripts/deploy.ts` (wrangler 4.171).
- Related: DEC-033, DEC-034, `deploy/production.json`, MEM-017.

- **Workers Free allows 5 cron triggers per account.** The account already uses all 5, so `snapfzz-billing-billing` deploys its script and routes, but wrangler fails with code 10072 on its cron (the daily renewal and expiry sweep). `scripts/deploy.ts` logs a warning and carries on. Workers Paid raises the limit to 1,000.
- **Resend sending keys are scoped to a domain.** A key made for one domain is refused for another with 403 "not authorized to send emails from …". The sign-in key comes from `SNAPFZZ_RESEND_API_KEY` at deploy and is written to `EMAIL_API_KEY` on every deploy, so a stale environment value overwrites a working secret.
- **Leftover dev processes break the local stack.** An old `scripts/dev.ts proxy` process kept ports 8787–8793 after a rename, and every e2e step failed with `no dev target ''`. Kill old proxies before `bun run dev:stack`.
- **A new custom domain can answer 502 for a few minutes** after `wrangler deploy` while its certificate is issued. The API hostnames were healthy at once; `platform.snapfzz.com` took a few minutes.
- Result on 2026-12-05 on `*.snapfzz.com`: magic-link email sent, sign-in, test key, `evm.tx.decode@1.0.0` charged 1 credit, bad input and version 9 charged 0, feedback 201 then 409, MCP listed 4 tools, billing and usage read back the calls.
