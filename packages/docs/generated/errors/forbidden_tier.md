# `forbidden_tier`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**This plan cannot use this tier.**

The API's compute tier is not in the plan's allowed tiers (FR-JOB-7). Test keys allow instant, light and document tiers.

## What to do

Upgrade to PRO or MAX.

## Details

| | |
|---|---|
| Type | `forbidden_tier` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "forbidden_tier",
    "docs": "https://platform.snapfzz.com/docs/errors/forbidden_tier",
    "fix": "Upgrade to PRO or MAX.",
    "message": "This plan cannot use this tier",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden_tier"
  }
}
```
