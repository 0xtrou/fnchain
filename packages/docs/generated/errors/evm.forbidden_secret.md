# `evm.forbidden_secret`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Input looks like a private key or recovery phrase.**

Snapfzz never accepts private keys, seeds or mnemonics (ADR-006). A field meant for an address, signature or public data held a 32-byte secret-shaped value or a word list shaped like a recovery phrase. Nothing was stored or logged.

## What to do

Remove the secret from the request and move the funds if the key was exposed. Send only public data: addresses, signatures, unsigned transactions.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.forbidden_secret",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.forbidden_secret",
    "fix": "Remove the secret from the request and move the funds if the key was exposed. Send only public data: addresses, signatures, unsigned transactions.",
    "message": "Input looks like a private key or recovery phrase",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
