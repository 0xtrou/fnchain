# MEM-029 · Our own limiter replaces the Workers Rate Limiting binding

- Date: 2026-12-06.
- Source:
  - DEC-052 and ADR-033;
  - developers.cloudflare.com: "How KV works" and the Workers `Request` page (`IncomingRequestCfProperties`), both read on this date.
- Related: MEM-028 (its recommendation is superseded here; the facts it records about the binding stay true), `packages/security`.

- **What changed:**
  - The `[[ratelimits]]` bindings `LOOKUP_LIMIT` (namespace 7101) and `FEEDBACK_LIMIT` (7102) are gone from the gateway and the MCP worker.
  - `snapfzz_shared_edge::limit_ip` is gone too.
  - The security guard's burst rules replace them (`snapfzz_security_core::burst`):

| Rule | Limit |
|---|---|
| `burst-key-miss` | 60 per 60 s |
| `burst-feedback` | 20 per 60 s |
| `burst-sign-in` | 20 per 60 s |
| `burst-oauth` | 30 per 60 s |

- **Counting is per isolate:** counts are kept in isolate memory, keyed by client IP, and capped at 5,000 entries.
  - This is looser than the binding, which counted per location.
  - It still stops one address that floods one isolate, which is the case that matters.
  - Valid keys never reach the key-miss rule.
- **KV propagation:**
  - Cloudflare says a KV write is visible at once in the location that wrote it, and "may take up to 60 seconds or more" elsewhere.
  - The default `cacheTtl` is 60 s.
  - The docs give no per-key write rate. They warn against writing the same key "tens or hundreds of times per second".
  - The ban snapshot (`security:snapshot`) is written only when an admin changes a ban or a setting, so a new ban reaches every location in about 60 s, plus the guard's own 60 s cache.
- **TLS fields:**
  - `tlsVersion`, `tlsCipher`, `tlsClientCiphersSha1`, `tlsClientExtensionsSha1`, `tlsClientHelloLength`, `asn`, `asOrganization` and `colo` are on every plan.
  - JA3/JA4 exist only under `botManagement` (Bot Management), so the fingerprint does not use them.
