# `evm.invalid_user_op`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**UserOperation is not valid.**

The UserOperation mixes fields of two EntryPoint versions, has a paymaster field without its parts, has a field of the wrong size, or lacks a value that was not filled in.

## What to do

Send the fields of one version: v0.6 uses `init_code` and `paymaster_and_data`; v0.7 uses `factory`, `factory_data` and the `paymaster_*` fields. Send every gas and fee value, or list it in `fill`.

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
    "code": "evm.invalid_user_op",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_user_op",
    "fix": "Send the fields of one version: v0.6 uses `init_code` and `paymaster_and_data`; v0.7 uses `factory`, `factory_data` and the `paymaster_*` fields. Send every gas and fee value, or list it in `fill`.",
    "message": "UserOperation is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
