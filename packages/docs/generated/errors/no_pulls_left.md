# `no_pulls_left`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No draws left.**

The account has no draws available in this period.

## What to do

Draws come with each plan renewal.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "no_pulls_left",
    "docs": "https://platform.snapfzz.com/docs/errors/no_pulls_left",
    "fix": "Draws come with each plan renewal.",
    "message": "No draws left",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
