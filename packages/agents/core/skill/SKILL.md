---
name: fnchain
description: Find, call and report on Fnchain functional blockchain APIs (decode, encode, quote, verify) through the four MCP tools. Use when a task needs exact blockchain math or encoding.
---
# Fnchain

Fnchain serves small functional blockchain APIs: input in, output out. Nothing here signs or holds keys. Transaction APIs return unsigned transactions. Never send a private key, seed or mnemonic.

## Find an API

1. Call `list_resources` with `query` set to the task in plain words, for example "decode a transaction". It is a full-text search: ids, names, descriptions, input fields and chain names (ethereum, btc) all match, with plurals and one typo. Add `chain` (`evm`, `solana`, `ton`, `sui`, `bitcoin` or `multi`) to keep one chain.
2. Pick a resource from the result (`evm.tx`) and an action from its `matches` (`decode`). Results are best first and never cut: `total` counts every match, and `next_offset` is set when there is another page. With no match, read `hint` and `suggestions`. `local_tools` run free in the Fnchain CLI, not through these tools.
3. Call `get_resource_action_schema` with `resource` and `action`. It returns the input and output JSON Schema, a tested example, the credits per call and the error codes.

The resource `fnchain://api/<api-id>` has the same page as markdown, and `fnchain://catalog` lists every live API.

## Call it

Call `invoke_resource_action` with `resource`, `action` and `payload` (the input object). Leave `version` out for the default major, or pass a major such as `1`.

- Amounts are integers in the smallest unit (wei, lamports, sats), sent and returned as strings.
- The result's `structuredContent` is the API output. `content[0].text` is its one-line summary when the API has one.

## Credits

- Each call costs the credits shown by `get_resource_action_schema`. A failed call costs nothing.
- `_meta.credits_used` and `_meta.credits_remaining` in the result report the call and the balance. One credit is USD 0.01; amounts show up to three decimals.
- Plans and per-tier prices: `fnchain://pricing`.

## Errors

A failed call has `isError: true`. Its `structuredContent` is the error object: branch on `code`, read `fix`, fix the named `field` for invalid input, and retry the same call only when `retryable` is true. `insufficient_credits` carries a `pay_url` to hand to a person. Every code: `fnchain://errors`.

## Feedback

Every invoke result has `_meta.feedback_url` (over HTTP, the `X-Feedback-Url` header). If a result looks wrong, an error is unclear or the docs are missing something, POST once to that URL:

```json
{ "kind": "wrong_result", "message": "What happened and why it looks wrong.", "expected": "What you expected.", "agent": "name/version" }
```

`kind` is one of `bug`, `wrong_result`, `docs`, `error_message`, `feature`, `idea`, `other`. The URL works once and needs no key. Do not put secrets in the message.

More detail: [references/REFERENCE.md](references/REFERENCE.md).
