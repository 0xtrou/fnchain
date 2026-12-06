# `evm.too_many_rows`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The input has more rows than one job accepts.**

A Merkle distribution takes up to 500,000 rows and a price series up to 100,000 points per job, so that the work fits in a Worker's memory and time.

## What to do

Split the input into several jobs.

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
    "code": "evm.too_many_rows",
    "docs": "https://snapfzz.com/docs/errors/evm.too_many_rows",
    "fix": "Split the input into several jobs.",
    "message": "The input has more rows than one job accepts",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
