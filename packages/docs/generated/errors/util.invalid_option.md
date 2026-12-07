# `util.invalid_option`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**A render option is out of range.**

An option such as scale, width, height, an indicator period or a text length is outside its allowed range.

## What to do

Use scale 1 or 2, a width of 480 to 2,000 and a height of 320 to 1,200, indicator periods of 2 to 500, and short text. The `field` property names the option.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | util |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "util.invalid_option",
    "docs": "https://snapfzz.com/docs/errors/util.invalid_option",
    "fix": "Use scale 1 or 2, a width of 480 to 2,000 and a height of 320 to 1,200, indicator periods of 2 to 500, and short text. The `field` property names the option.",
    "message": "A render option is out of range",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
