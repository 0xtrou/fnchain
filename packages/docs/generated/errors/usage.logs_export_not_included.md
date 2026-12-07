# `usage.logs_export_not_included`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Logs export is not on the account.**

`GET /v1/logs/export` needs the benefit `logs_export` on the account. The account does not have it, or its trial ended.

## What to do

Pick the Logs export benefit in the app, or use the Logs page and `GET /v1/logs` to read single requests.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | usage |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "usage.logs_export_not_included",
    "docs": "https://snapfzz.com/docs/errors/usage.logs_export_not_included",
    "fix": "Pick the Logs export benefit in the app, or use the Logs page and `GET /v1/logs` to read single requests.",
    "message": "Logs export is not on the account",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
