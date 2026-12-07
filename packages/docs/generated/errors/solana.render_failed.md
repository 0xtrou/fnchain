# `solana.render_failed`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Image could not be rendered.**

The renderer rejected the image. This is a fault on our side and no credits are used.

## What to do

Retry once. If it fails again, send the request id to support.

## Details

| | |
|---|---|
| Type | `internal` |
| HTTP status | 500 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | solana |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "solana.render_failed",
    "docs": "https://snapfzz.com/docs/errors/solana.render_failed",
    "fix": "Retry once. If it fails again, send the request id to support.",
    "message": "Image could not be rendered",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "internal"
  }
}
```
