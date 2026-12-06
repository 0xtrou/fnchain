# `evm.work_too_large`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job would simulate too much.**

One optimization simulates at most 200,000,000 steps (paths times periods times candidate ranges).

## What to do

Lower the number of paths, periods or candidate ranges.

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
    "code": "evm.work_too_large",
    "docs": "https://snapfzz.com/docs/errors/evm.work_too_large",
    "fix": "Lower the number of paths, periods or candidate ranges.",
    "message": "The job would simulate too much",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
