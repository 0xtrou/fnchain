# `evm.bad_node_response`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The node answered with something unexpected.**

The node returned a result that does not have the shape the JSON-RPC method promises, for example a call result that is not hex or a block without a state root. This usually means the URL points at a node on another network or at a non-standard endpoint.

## What to do

Retry. If it keeps failing, the node configured for this network is not a standard EVM JSON-RPC endpoint.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.bad_node_response",
    "docs": "https://snapfzz.com/docs/errors/evm.bad_node_response",
    "fix": "Retry. If it keeps failing, the node configured for this network is not a standard EVM JSON-RPC endpoint.",
    "message": "The node answered with something unexpected",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
