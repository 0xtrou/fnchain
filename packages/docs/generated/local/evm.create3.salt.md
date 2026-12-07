# `evm.create3.salt`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

CREATE3, same address on every chain. Runs in the CLI, free.

| | |
|---|---|
| Command | `snapfzz salt create3` |
| Cost | Free. No credits, no API key. |
| Chain | evm |
| Runs | On your machine; nothing is hosted by Snapfzz |
| HTTP | `POST /v1/evm/create3/salt` returns [`local_tool`](../errors/local_tool.md) |

## Input

deployer address and pattern (leading zero bytes or hex prefix).

## Output

salt (bytes32) and the CREATE3 address it gives, the same on every EVM chain.

## Example

```sh
snapfzz salt create3 --deployer 0x… --zeros 4
```

Install the CLI with `npm i -g @snapfzz/cli`. The CLI downloads the runner on first use and checks its checksum and signature.
