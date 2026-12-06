# `security.ban_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Ban not found.**

No ban with this id exists. It may have been removed already.

## What to do

List the bans and pick an id from the list.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | security |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "security.ban_not_found",
    "docs": "https://snapfzz.com/docs/errors/security.ban_not_found",
    "fix": "List the bans and pick an id from the list.",
    "message": "Ban not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
