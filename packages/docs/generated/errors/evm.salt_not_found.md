# `evm.salt_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No salt found within the iteration limit.**

None of the salts tried gives an address with the requested flags. Each try has a 1 in 16,384 chance.

## What to do

Send the returned `next_salt` as `start_salt` to continue the search.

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
    "code": "evm.salt_not_found",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.salt_not_found",
    "fix": "Send the returned `next_salt` as `start_salt` to continue the search.",
    "message": "No salt found within the iteration limit",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
