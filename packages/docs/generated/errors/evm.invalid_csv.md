# `evm.invalid_csv`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The uploaded CSV is not valid.**

Every line must be `address,amount` (a header line is allowed). The `row` property gives the line number.

## What to do

Fix the named line. Addresses are 0x hex, amounts are non-negative integers in the smallest unit.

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
    "code": "evm.invalid_csv",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_csv",
    "fix": "Fix the named line. Addresses are 0x hex, amounts are non-negative integers in the smallest unit.",
    "message": "The uploaded CSV is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
