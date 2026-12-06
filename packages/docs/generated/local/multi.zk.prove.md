# `multi.zk.prove`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

ZK proving. Runs in the CLI, free.

| | |
|---|---|
| Command | `snapfzz zk prove` |
| Cost | Free. No credits, no API key. |
| Chain | multi |
| Runs | On your machine; nothing is hosted by Snapfzz |
| HTTP | `POST /v1/zk/prove` returns [`local_tool`](../errors/local_tool.md) |

## Input

circuit (Circom, Noir or SP1) and input, with your own toolchain installed.

## Output

proof.

## Example

```sh
snapfzz zk prove --system noir --circuit ./circuit --input input.json
```

Install the CLI with `npm i -g @snapfzz/cli`. The CLI downloads the runner on first use and checks its checksum and signature.
