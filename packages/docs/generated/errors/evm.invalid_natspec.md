# `evm.invalid_natspec`

<!-- Generated from code by snapfzz-docs 0.1.1 (packages/docs). Do not edit: run `bun run docs:build`. -->

**NatSpec JSON is not valid.**

`userdoc` and `devdoc` must be the JSON objects solc writes: `methods`, `events`, `errors` and `stateVariables` are objects keyed by signature or name.

## What to do

Send the `userdoc` and `devdoc` objects from solc's output unchanged.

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
    "code": "evm.invalid_natspec",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_natspec",
    "fix": "Send the `userdoc` and `devdoc` objects from solc's output unchanged.",
    "message": "NatSpec JSON is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
