# `evm.invalid_hook_flags`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Hook permission flags are not valid.**

A flag name is unknown, or a return-delta flag is set without its base flag, which Uniswap v4 rejects.

## What to do

Use the flag names from Hooks.sol, and set beforeSwap with beforeSwapReturnDelta (and the same for the other return-delta flags).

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
    "code": "evm.invalid_hook_flags",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_hook_flags",
    "fix": "Use the flag names from Hooks.sol, and set beforeSwap with beforeSwapReturnDelta (and the same for the other return-delta flags).",
    "message": "Hook permission flags are not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
