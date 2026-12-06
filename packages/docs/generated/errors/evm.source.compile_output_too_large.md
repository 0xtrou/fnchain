# `evm.source.compile_output_too_large`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Compiler output is too large.**

The compiler produced more than 16 MiB of output, which is more than one response can carry.

## What to do

Compile fewer contracts in one request.

## Details

| | |
|---|---|
| Type | `job_failed` |
| HTTP status | 500 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.source.compile_output_too_large",
    "docs": "https://snapfzz.com/docs/errors/evm.source.compile_output_too_large",
    "fix": "Compile fewer contracts in one request.",
    "message": "Compiler output is too large",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "job_failed"
  }
}
```
