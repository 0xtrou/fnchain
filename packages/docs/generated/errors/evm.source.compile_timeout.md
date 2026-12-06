# `evm.source.compile_timeout`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Compilation took too long.**

The compiler did not finish within 20 seconds, so it was stopped. Very large projects and the Yul IR pipeline (`via_ir`) can exceed this.

## What to do

Send fewer or smaller files, turn `via_ir` off, or compile with the optimizer off.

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
    "code": "evm.source.compile_timeout",
    "docs": "https://snapfzz.com/docs/errors/evm.source.compile_timeout",
    "fix": "Send fewer or smaller files, turn `via_ir` off, or compile with the optimizer off.",
    "message": "Compilation took too long",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "job_failed"
  }
}
```
