# `security.admin_unauthorized`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Admin token is not valid.**

The security admin endpoints need `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`.

## What to do

Use the service token configured for the admin app.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | security |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "security.admin_unauthorized",
    "docs": "https://snapfzz.com/docs/errors/security.admin_unauthorized",
    "fix": "Use the service token configured for the admin app.",
    "message": "Admin token is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
