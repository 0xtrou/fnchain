# `evm.unsupported_network`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Network is not supported by this API.**

The network is a supported EVM network, but this API has no way to read what it needs there: `evm.fee.l2` needs a network with a known L1 data fee oracle (OP stack, Scroll or Arbitrum).

## What to do

Send a network the API lists in its description, for example `evm:10`, `evm:8453` or `evm:42161`.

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
    "code": "evm.unsupported_network",
    "docs": "https://snapfzz.com/docs/errors/evm.unsupported_network",
    "fix": "Send a network the API lists in its description, for example `evm:10`, `evm:8453` or `evm:42161`.",
    "message": "Network is not supported by this API",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
