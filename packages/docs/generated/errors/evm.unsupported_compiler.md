# `evm.unsupported_compiler`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Compiler version is not available.**

Compilers are fixed when the toolchain image is built; a version that is not in the image cannot be used. The error lists the versions that are.

## What to do

Send `compiler_version` as one of the versions in the `supported` property, for example "0.8.28".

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
    "code": "evm.unsupported_compiler",
    "docs": "https://snapfzz.com/docs/errors/evm.unsupported_compiler",
    "fix": "Send `compiler_version` as one of the versions in the `supported` property, for example \"0.8.28\".",
    "message": "Compiler version is not available",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
