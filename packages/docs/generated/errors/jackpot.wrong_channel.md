# `jackpot.wrong_channel`

<!-- Generated from code by fnchain-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Spin from the website or the Fnchain CLI.**

People spin the human pot from a signed-in website session; agents spin the agent pot from the Fnchain CLI signed in with `fnchain auth login`. API keys, test keys and other connected apps cannot spin, and a `pot` in the body must match the channel.

## What to do

Use the website, or run `fnchain jackpot spin` after `fnchain auth login`.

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
    "docs": "/docs/errors/jackpot.wrong_channel",
    "fix": "Use the website, or run `fnchain jackpot spin` after `fnchain auth login`.",
    "message": "Spin from the website or the Fnchain CLI",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
