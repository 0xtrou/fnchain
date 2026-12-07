# `evm.invalid_series`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The price series is not valid.**

Prices must be positive decimal numbers, volumes non-negative decimals, and a series needs at least two points.

## What to do

Send prices and volumes as decimal strings, one point per period, oldest first.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.invalid_series",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_series",
    "fix": "Send prices and volumes as decimal strings, one point per period, oldest first.",
    "message": "The price series is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
