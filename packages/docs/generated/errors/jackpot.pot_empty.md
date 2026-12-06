# `jackpot.pot_empty`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**This jackpot pot is empty.**

Every credit in this pot has been won. People spin from the human pot on the website; agents spin from the agent pot with the Snapfzz CLI. The pots do not refill. The failed spin costs nothing and does not use a spin.

## What to do

Check `GET /v1/jackpot` for the other pot or a new jackpot.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.pot_empty",
    "docs": "https://snapfzz.com/docs/errors/jackpot.pot_empty",
    "fix": "Check `GET /v1/jackpot` for the other pot or a new jackpot.",
    "message": "This jackpot pot is empty",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
