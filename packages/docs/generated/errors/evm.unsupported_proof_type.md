# `evm.unsupported_proof_type`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Proof type is not supported.**

`evm.proof.verify` checks Merkle-Patricia proofs: `account` and `storage` proofs from eth_getProof, and a generic `trie` proof. Zero-knowledge proofs are not verified.

## What to do

Set `proof_type` to `account`, `storage` or `trie`.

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
    "code": "evm.unsupported_proof_type",
    "docs": "https://snapfzz.com/docs/errors/evm.unsupported_proof_type",
    "fix": "Set `proof_type` to `account`, `storage` or `trie`.",
    "message": "Proof type is not supported",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
