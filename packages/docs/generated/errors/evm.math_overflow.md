# `evm.math_overflow`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Result does not fit in 256 bits.**

The inputs produce an intermediate or final value larger than the contracts allow, so the swap would revert on chain.

## What to do

Check the units of the inputs: amounts are integers in the smallest unit.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.math_overflow",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.math_overflow",
    "fix": "Check the units of the inputs: amounts are integers in the smallest unit.",
    "message": "Result does not fit in 256 bits",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
