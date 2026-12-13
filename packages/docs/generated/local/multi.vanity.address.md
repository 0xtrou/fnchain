# `multi.vanity.address`

<!-- Generated from code by fnchain-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

Vanity address (split-key). Runs in the CLI, free.

| | |
|---|---|
| Command | `fnchain vanity` |
| Cost | Free. No credits, no API key. |
| Chain | multi |
| Runs | On your machine; nothing is hosted by Fnchain |
| HTTP | `POST /v1/vanity/address` returns [`local_tool`](../errors/local_tool.md) |

## Input

pattern and your public key.

## Output

a partial key that you combine with your private key on your own machine; the key never leaves it.

## Example

```sh
fnchain vanity --chain evm --prefix 0xdead
```

Install the CLI with `npm i -g @fnchain/cli`. The CLI downloads the runner on first use and checks its checksum and signature.
