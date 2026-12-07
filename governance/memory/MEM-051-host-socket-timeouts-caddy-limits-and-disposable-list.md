# MEM-051 · Engine host socket timeouts, Caddy limits, and the disposable-domain list

- Date: 2026-12-07. Source: the security follow-ups of MEM-047 (findings 4, 7, 8), tested in the container; caddyserver.com docs for `reverse_proxy`, `request_body` and `timeouts`, read the same day; the disposable-email-domains repository. Related: ADR-045, ADR-047, DEC-070, DEC-072, MEM-024, MEM-047.

## Engine host
- **tiny_http 0.12 has no timeout setting** and accepts connections itself. Setting `SO_RCVTIMEO` / `SO_SNDTIMEO` on the listening socket works on Linux: accepted sockets inherit them. Checked by `a_silent_client_is_disconnected` (`tests/signature.rs`): with the call removed the test waits the client's full 10 s; with it the host drops the connection after 0.5 s. On Linux a timed-out read is `WouldBlock`, and tiny_http closes the connection without an answer.
- A whole body is bounded by a deadline reader on top (each read is at most one idle wait), so a body takes at most the deadline plus 20 s.
- Calls now run on a fixed pool (`pool.rs`), not on the request threads: the request thread answers `upstream_unavailable` at 25 s and the work keeps its pool thread until it ends. The node health memory of ADR-042 moved with it to the pool threads.
- A queue consumer runs at most 15 minutes (MEM-024), so the host ends a job stream at 15 minutes with `jobs.run_timeout`.

## Caddy (docs, 2026-12-07)
- `request_body { max_size }` is experimental and needs v2.10+; over the limit is 413 at once when `Content-Length` says so. Its old `read_timeout`/`write_timeout` moved to the per-route `timeouts` directive (`read_timeout`, `write_timeout`, optional min rate).
- The global `servers { timeouts { read_body, write } }` options are server-wide, so they would also cut the other sites on the VPS Caddy (Odoo's websocket). The engine block uses per-route `timeouts` and the `reverse_proxy` transport timeouts instead (`dial_timeout` 3s default, `response_header_timeout`, `read_timeout`, `write_timeout` no default, `keepalive` 2m default).
- Caddy's idle keep-alive to the host must be shorter than the host's 20 s read timeout (`keepalive 10s`), or Caddy may reuse a connection the host just closed.
- The exact block is in `packages/host/README.md`. Em applies it on the VPS; the installed Caddy version was not checked from here.

## Disposable domains
- Source: `https://raw.githubusercontent.com/disposable-email-domains/disposable-email-domains/main/disposable_email_blocklist.conf`, CC0, 10,520 domains on 2026-12-07. Vendored as `packages/identity/core/data/disposable-domains.json`, 16 per line to stay under 1,000 lines; `bun run identity:disposable` refreshes it, `--check` validates it offline. It contains `notmailinator.com`, so do not use that name as a "clean" example in tests.
- Gmail, Outlook, Proton, iCloud and Apple's private relay are not on it; the script refuses a few mailbox providers whatever the source says.
- Folding one mailbox: drop `+tag` for every domain, and dots for gmail.com and googlemail.com. The backfill SQL in migration 0011 and the Rust function agree on `packages/identity/vectors/canonical-email.json` (checked by `scripts/identity-free-grants.test.ts`).
