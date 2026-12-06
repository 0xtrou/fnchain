# `evm.invalid_storage_layout`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Storage layout is not valid.**

The value is not a solc `storageLayout` object: it needs `storage` (a list of variables with `label`, `slot`, `offset` and `type`) and `types`. Slots and offsets are decimal strings or numbers, and every variable's type must be in `types`.

## What to do

Send the `storageLayout` from the solc output for each version, or the `storage_layout` field of an `evm.source.compile` result.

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
    "code": "evm.invalid_storage_layout",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_storage_layout",
    "fix": "Send the `storageLayout` from the solc output for each version, or the `storage_layout` field of an `evm.source.compile` result.",
    "message": "Storage layout is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
