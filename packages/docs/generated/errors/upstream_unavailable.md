# `upstream_unavailable`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**A service we depend on is not answering.**

An RPC provider, payment provider or internal Worker failed or timed out.

## What to do

Retry with backoff. Failed calls cost no credits.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "upstream_unavailable",
    "docs": "https://snapfzz.com/docs/errors/upstream_unavailable",
    "fix": "Retry with backoff. Failed calls cost no credits.",
    "message": "A service this call depends on did not answer. Retry in a moment.",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
