# `api_version_sunset`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**This version of the API has been retired.**

The major version you pinned passed its sunset date (ADR-025). Deprecated versions announce it in the Sunset header.

## What to do

Move to a live major version. The API reference lists each version's changes.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "api_version_sunset",
    "docs": "https://platform.snapfzz.com/docs/errors/api_version_sunset",
    "fix": "Move to a live major version. The API reference lists each version's changes.",
    "message": "This version of the API has been retired",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
