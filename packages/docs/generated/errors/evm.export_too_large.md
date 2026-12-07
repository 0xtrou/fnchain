# `evm.export_too_large`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The export has too many logs.**

One export holds at most 2,000,000 logs.

## What to do

Export a shorter block range.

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
    "code": "evm.export_too_large",
    "docs": "https://snapfzz.com/docs/errors/evm.export_too_large",
    "fix": "Export a shorter block range.",
    "message": "The export has too many logs",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
