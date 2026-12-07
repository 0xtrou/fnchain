# `jackpot.wrong_channel`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Spin from the website or the Snapfzz CLI.**

People spin the human pot from a signed-in website session; agents spin the agent pot from the Snapfzz CLI signed in with `snapfzz auth login`. API keys, test keys and other connected apps cannot spin, and a `pot` in the body must match the channel.

## What to do

Use the website, or run `snapfzz jackpot spin` after `snapfzz auth login`.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.wrong_channel",
    "docs": "https://snapfzz.com/docs/errors/jackpot.wrong_channel",
    "fix": "Use the website, or run `snapfzz jackpot spin` after `snapfzz auth login`.",
    "message": "Spin from the website or the Snapfzz CLI",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
