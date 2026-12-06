# `evm.empty_input`

<!-- Generated from code by snapfzz-docs 0.1.1 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The input has no rows.**

The job needs at least one row (or one price point) to work on.

## What to do

Send at least one row.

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
    "code": "evm.empty_input",
    "docs": "https://snapfzz.com/docs/errors/evm.empty_input",
    "fix": "Send at least one row.",
    "message": "The input has no rows",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
