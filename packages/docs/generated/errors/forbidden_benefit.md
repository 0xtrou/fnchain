# `forbidden_benefit`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Benefit needs a higher plan.**

The benefit's `min_plan` is above the current plan (FR-BN-1).

## What to do

Pick another benefit, or upgrade.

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
    "code": "forbidden_benefit",
    "docs": "https://platform.snapfzz.com/docs/errors/forbidden_benefit",
    "fix": "Pick another benefit, or upgrade.",
    "message": "Benefit needs a higher plan",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden_tier"
  }
}
```
