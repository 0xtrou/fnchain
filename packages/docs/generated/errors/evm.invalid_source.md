# `evm.invalid_source`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Solidity source could not be read.**

The source is empty, larger than 512 KiB, has braces that do not match, or holds no contract, interface or library.

## What to do

Send the Solidity source text of one or more files, with each contract body in braces. Imports are not followed: paste the files you want drawn or documented.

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
    "code": "evm.invalid_source",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_source",
    "fix": "Send the Solidity source text of one or more files, with each contract body in braces. Imports are not followed: paste the files you want drawn or documented.",
    "message": "Solidity source could not be read",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
