# `evm.compilation_failed`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The compiler reported errors in the sources.**

The sources do not compile with the chosen compiler version and settings: a syntax or type error, a missing import, or a feature the version does not have. The `errors` property holds the compiler's messages with their locations.

## What to do

Fix the errors listed in `errors`, include every imported file in `sources`, and pick the compiler version the sources were written for.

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
    "code": "evm.compilation_failed",
    "docs": "https://snapfzz.com/docs/errors/evm.compilation_failed",
    "fix": "Fix the errors listed in `errors`, include every imported file in `sources`, and pick the compiler version the sources were written for.",
    "message": "The compiler reported errors in the sources",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
