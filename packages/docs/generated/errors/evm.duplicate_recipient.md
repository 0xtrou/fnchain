# `evm.duplicate_recipient`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**A recipient appears more than once.**

Each address may have one row in a distribution. Two rows for one address would let it claim twice with different proofs.

## What to do

Add up the amounts of the repeated address into one row and send the list again.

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
    "code": "evm.duplicate_recipient",
    "docs": "https://snapfzz.com/docs/errors/evm.duplicate_recipient",
    "fix": "Add up the amounts of the repeated address into one row and send the list again.",
    "message": "A recipient appears more than once",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
