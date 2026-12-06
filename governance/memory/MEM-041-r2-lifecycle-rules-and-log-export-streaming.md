# MEM-041 · R2 lifecycle rules and streaming a log export

- Date: 2026-12-06.
- Source: developers.cloudflare.com, R2 object lifecycles page, read on this date; `worker` crate 0.9.0 source (`r2/builder.rs`, `response.rs`).
- Related: DEC-066, DEC-040, MEM-024, ADR-031.

- **Lifecycle commands (wrangler):** `wrangler r2 bucket lifecycle add <bucket> [options]`, `list`, `remove --id <rule>`, and `set --file <json>` (replaces the whole configuration; the file has the shape of the put-lifecycle API body). A rule can be limited to one prefix and expires objects by age in days (or on a date). `scripts/deploy.ts storage` uses `add <bucket> <name> <prefix> --expire-days <n> -y`, as it did for `raw/` (DEC-040); it skips a rule whose name is already listed.
- **Limits and timing:** up to 1,000 rules per bucket; objects are usually removed within 24 hours of their expiry time; a new rule applies to new uploads at once and to existing objects within about a day, longer on large buckets; deleted objects stop billing. Managing rules needs an API token with the `Workers R2 Storage Write` permission.
- **Prefix rule for logs:** every account id starts with `acc_`, so one rule on the prefix `acc_` covers `{account_id}/...` without touching `raw/` or the old `audit/`. The lifecycle clock is the object's creation time, which is the request day plus a few seconds.
- **Not verified:** the exact name the list output prints for a rule added with the CLI (the deploy script matches on the rule name it passes); a first run on production should be followed by `wrangler r2 bucket lifecycle list snapfzz-raw`.
- **Streaming in a Worker:** `Response::from_stream` takes any `TryStream` of byte chunks, and `bucket.list().prefix(..).cursor(..).limit(..)` pages through keys (1,000 at most). The export lists 100 keys, then reads and sends one object at a time, so memory is one page of keys plus one object (about 110 KB at most, MEM-024) against the 128 MB limit. A failed listing ends the stream with an error after the 200 status was sent, so a client must treat a truncated download as incomplete.
- **R2 keys are case sensitive**, which is why the account id is used as it is and the trailing slash is part of the prefix (`acc_1/` does not match `acc_10/`).
