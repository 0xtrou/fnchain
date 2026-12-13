# fnchain CLI reference (0.1.6)

<!-- Generated from the command registry by packages/cli/scripts/docs.ts. Do not edit: run `bun run docs:build`. -->

Install with `npm install -g @fnchain/cli`, then run `fnchain auth login`.

## Commands

| Command | What it does |
|---|---|
| [`auth login`](#fnchain-auth-login) | Sign in with a one-time code entered on the website, and keep the sign-in in your OS credential store. |
| [`auth logout`](#fnchain-auth-logout) | Sign out: revoke the CLI's tokens and remove them from this machine. |
| [`auth status`](#fnchain-auth-status) | Show who is signed in, how, until when, and the plan. |
| [`search`](#fnchain-search) | Find live APIs and free local tools by what they do. Full-text: ids, names, descriptions, input fields and chain names; plurals and typos are fine. |
| [`describe`](#fnchain-describe) | Show an API's route, price, input fields and an example. |
| [`call`](#fnchain-call) | Call an API with JSON input and print its output. |
| [`pricing`](#fnchain-pricing) | Show plans, prices and top-up rates. |
| [`status`](#fnchain-status) | Show the link to the deployment's status page, if it has one. |
| [`jobs list`](#fnchain-jobs-list) | List your recent jobs (queued APIs). |
| [`jobs show`](#fnchain-jobs-show) | Show a job: status, summary and result file. |
| [`jobs result`](#fnchain-jobs-result) | Download the result file of a finished job. |
| [`jobs cancel`](#fnchain-jobs-cancel) | Cancel a queued or running job. A cancelled job costs nothing. |
| [`keys list`](#fnchain-keys-list) | List API keys. |
| [`keys create`](#fnchain-keys-create) | Create an API key. Needs your approval on the website. |
| [`keys roll`](#fnchain-keys-roll) | Replace a key's secret. The old secret stops working at once. Needs approval. |
| [`keys revoke`](#fnchain-keys-revoke) | Revoke a key. Calls with it stop working at once. Needs approval. |
| [`mcp list`](#fnchain-mcp-list) | List apps connected over MCP or OAuth, with today's spend and limit. |
| [`mcp request`](#fnchain-mcp-request) | Print how to add the Fnchain MCP server to an agent: the exact command or config for each client. Consent always happens on the website. |
| [`mcp limit`](#fnchain-mcp-limit) | Set a connection's daily spend limit in dollars, or none. Needs approval. |
| [`mcp remove`](#fnchain-mcp-remove) | Disconnect an app. Its tokens stop working at once. Needs approval. |
| [`usage`](#fnchain-usage) | Calls and credits per day, per API and per key. |
| [`usage calls`](#fnchain-usage-calls) | The latest calls. |
| [`logs list`](#fnchain-logs-list) | Search the audit log of requests. |
| [`logs tail`](#fnchain-logs-tail) | Follow requests as they happen, newest last, until Ctrl-C. |
| [`logs show`](#fnchain-logs-show) | Show one request with its input and output, as kept in the audit log. |
| [`billing status`](#fnchain-billing-status) | Plan, credits left and when they renew. |
| [`billing orders`](#fnchain-billing-orders) | Plan and top-up orders. |
| [`billing invoices`](#fnchain-billing-invoices) | Invoices, newest first. |
| [`billing quote`](#fnchain-billing-quote) | Price a plan for this account, with any promotion. |
| [`billing plan`](#fnchain-billing-plan) | Choose or change plan: approve on the website. A first plan is paid on the checkout page. |
| [`billing topup`](#fnchain-billing-topup) | Buy credits: approve on the website, then pay on the checkout page. |
| [`billing cancel`](#fnchain-billing-cancel) | Cancel the plan at the end of the period. Needs approval. |
| [`perks list`](#fnchain-perks-list) | Perks you picked and the ones you can pick. |
| [`perks set`](#fnchain-perks-set) | Pick your perks (replaces the current picks). |
| [`draws status`](#fnchain-draws-status) | Draws left this month and how close the guaranteed reward is. |
| [`draws pull`](#fnchain-draws-pull) | Use draws. Results are rolled on the server. |
| [`draws history`](#fnchain-draws-history) | Past draws, newest first. |
| [`jackpot`](#fnchain-jackpot) | Free jackpot: what is left in each pot and when you can spin. |
| [`jackpot spin`](#fnchain-jackpot-spin) | Spin the free jackpot for the agent pot. Every spin wins credits. |
| [`account show`](#fnchain-account-show) | Your account: email, name, id and when it was created. |
| [`account passkeys list`](#fnchain-account-passkeys-list) | Passkeys that can sign in to the website. |
| [`account passkeys remove`](#fnchain-account-passkeys-remove) | Remove a passkey. Needs approval. |
| [`feedback list`](#fnchain-feedback-list) | Feedback your agents sent, as tickets with the team's replies. |
| [`feedback show`](#fnchain-feedback-show) | Read a ticket and its replies. |
| [`feedback reply`](#fnchain-feedback-reply) | Reply on a ticket. Never paste keys or secrets. |
| [`feedback close`](#fnchain-feedback-close) | Close a ticket. A new reply opens it again. |
| [`approvals list`](#fnchain-approvals-list) | Approval requests and what happened to them. |
| [`approvals wait`](#fnchain-approvals-wait) | Wait until a request is approved or denied. Exit 0 when approved. |
| [`approvals cancel`](#fnchain-approvals-cancel) | Cancel a request so it can no longer be used. |
| [`salt create2`](#fnchain-salt-create2) | Find a CREATE2 salt that gives a contract address with leading zeros or a pattern. Runs on this machine, free. |
| [`salt create3`](#fnchain-salt-create3) | Find a CREATE3 salt: the same vanity address on every chain, whatever the contract's code. Runs on this machine, free. |
| [`vanity`](#fnchain-vanity) | Find a vanity contract address (CREATE2 or CREATE3 salt). Runs on this machine, free; no private key is involved. |
| [`zk prove`](#fnchain-zk-prove) | Make a ZK proof on this machine, free. The local prover is not released yet. |
| [`completion`](#fnchain-completion) | Print a shell completion script. |

## Flags for every command

| Flag | |
|---|---|
| `--json` | Print JSON instead of text. |
| `--no-color` | Print without colour. |
| `--quiet`, `-q` | Print only what a script needs. |
| `--help`, `-h` | Show help for the command. |

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done. |
| 1 | Something else failed (network, server, some `--batch` lines). |
| 2 | Invalid input: unknown command or flag, bad JSON, missing argument. |
| 3 | Not signed in, or not allowed. |
| 4 | Not enough credits. |
| 5 | Rate limited. |
| 6 | Approval needed, denied, expired or cancelled. |

## Environment

| Variable | |
|---|---|
| `FNCHAIN_TOKEN` | A CLI access token to use instead of the credential store (CI). Never refreshed or saved. |
| `FNCHAIN_API_KEY` | An API key for `fnchain call` and `fnchain jobs`; no sign-in or credential store needed (CI, containers). Otherwise they use your sign-in. |
| `FNCHAIN_ENV=local` | Use the local development stack (also the default when no origin is set). |
| `FNCHAIN_*_ORIGIN`, `FNCHAIN_MCP_URL` | Point the CLI at your deployment (https only; unset, the local stack). A warning is printed for hosts outside the site's domain. |
| `FNCHAIN_NO_BROWSER` | Never open a browser; print links instead. |
| `FNCHAIN_NO_CACHE` | Do not cache the public API list on disk. |
| `NO_COLOR`, `FORCE_COLOR` | Turn colour off or on. |

## auth

### `fnchain auth login`

Sign in with a one-time code entered on the website, and keep the sign-in in your OS credential store.

Usage: `fnchain auth login [flags]`

| Flag | |
|---|---|
| `--no-browser` | Print the link instead of opening a browser. |
| `--loopback` | Sign in with a redirect to this machine instead of a code. |

```bash
fnchain auth login
fnchain auth login --no-browser
```

<sub>auth.login · 1.1.1</sub>

### `fnchain auth logout`

Sign out: revoke the CLI's tokens and remove them from this machine.

Usage: `fnchain auth logout`

<sub>auth.logout · 1.0.0</sub>

### `fnchain auth status`

Show who is signed in, how, until when, and the plan.

Usage: `fnchain auth status`

<sub>auth.status · 1.0.0</sub>

## search

### `fnchain search`

Find live APIs and free local tools by what they do. Full-text: ids, names, descriptions, input fields and chain names; plurals and typos are fine.

Usage: `fnchain search [query...] [flags]`

| Argument | |
|---|---|
| `<query>` (optional) (one or more) | Words to look for, like 'swap quote' or 'decode tx'. Leave out or * to list everything. |

| Flag | |
|---|---|
| `--limit <n>` | Most results to show, 1 to 100. Default `20`. |
| `--offset <n>` | Skip this many results (the next_offset of the previous page). Default `0`. |
| `--chain <value>` | Keep one chain: evm, solana, ton, sui, bitcoin or multi (ethereum, btc work too). |

```bash
fnchain search decode transaction
fnchain search liquidation price --json
fnchain search --chain evm --limit 100
```

<sub>search · 1.1.0</sub>

## describe

### `fnchain describe`

Show an API's route, price, input fields and an example.

Usage: `fnchain describe <api>`

| Argument | |
|---|---|
| `<api>` | API id, like evm.tx.decode. |

```bash
fnchain describe evm.amm.quote
```

<sub>describe · 1.0.0</sub>

## call

### `fnchain call`

Call an API with JSON input and print its output.

Usage: `fnchain call <api> [flags]`

| Argument | |
|---|---|
| `<api>` | API id, like evm.tx.decode. |

| Flag | |
|---|---|
| `--data <value>`, `-d` | Input as JSON. |
| `--file <value>`, `-f` | Read the input from a JSON file, or - for stdin. |
| `--batch <value>` | Call once per line of an NDJSON file (or - for stdin); print one result per line as each finishes. |
| `--concurrency <n>` | Calls in flight with --batch, 1 to 16. Default `4`. |
| `--ordered` | With --batch, print results in input order. |
| `--raw` | Print the response body exactly as it arrives, streamed. |
| `--api-version <value>` | Major version to call (Fnchain-Version header). |

```bash
fnchain call evm.amm.quote --data '{"model":"constant_product","amount_in":"1000","reserve_in":"10000","reserve_out":"10000"}'
fnchain call evm.tx.decode --batch txs.ndjson --concurrency 8 > decoded.ndjson
```

<sub>call · 1.1.0</sub>

## pricing

### `fnchain pricing`

Show plans, prices and top-up rates.

Usage: `fnchain pricing`

<sub>pricing · 1.0.0</sub>

## status

### `fnchain status`

Show the link to the deployment's status page, if it has one.

Usage: `fnchain status`

<sub>status · 2.0.0</sub>

## jobs

### `fnchain jobs list`

List your recent jobs (queued APIs).

Usage: `fnchain jobs list [flags]`

| Flag | |
|---|---|
| `--limit <n>` | Most jobs to show. Default `20`. |

<sub>jobs.list · 1.0.0</sub>

### `fnchain jobs show`

Show a job: status, summary and result file.

Usage: `fnchain jobs show <id> [flags]`

| Argument | |
|---|---|
| `<id>` | The job id, like job_6g2R3Lcc9s3zhxIE5nk7vk. |

| Flag | |
|---|---|
| `--wait` | Wait until the job has finished. |
| `--timeout <n>` | Seconds to wait at most with --wait. Default `600`. |

```bash
fnchain jobs show job_6g2R3Lcc9s3zhxIE5nk7vk --wait
```

<sub>jobs.show · 1.0.0</sub>

### `fnchain jobs result`

Download the result file of a finished job.

Usage: `fnchain jobs result <id> [flags]`

| Argument | |
|---|---|
| `<id>` | The job id. |

| Flag | |
|---|---|
| `--out <value>` | Write the file here instead of to standard output. |

```bash
fnchain jobs result job_6g2R3Lcc9s3zhxIE5nk7vk --out claims.ndjson
```

<sub>jobs.result · 1.0.0</sub>

### `fnchain jobs cancel`

Cancel a queued or running job. A cancelled job costs nothing.

Usage: `fnchain jobs cancel <id>`

| Argument | |
|---|---|
| `<id>` | The job id. |

<sub>jobs.cancel · 1.0.0</sub>

## keys

### `fnchain keys list`

List API keys.

Usage: `fnchain keys list [flags]`

| Flag | |
|---|---|
| `--all` | Include revoked keys. |

<sub>keys.list · 1.0.0</sub>

### `fnchain keys create`

Create an API key. Needs your approval on the website. Needs an approval on the website.

Usage: `fnchain keys create <name> [flags]`

| Argument | |
|---|---|
| `<name>` | A name you will recognise, like 'prod bot'. |

| Flag | |
|---|---|
| `--mode <value>` | live spends credits; test answers from test credits. One of `live`, `test`. Default `test`. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

```bash
fnchain keys create 'prod bot' --mode live
```

<sub>keys.create · 1.0.0</sub>

### `fnchain keys roll`

Replace a key's secret. The old secret stops working at once. Needs approval.

Usage: `fnchain keys roll <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Key id from fnchain keys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>keys.roll · 1.0.0</sub>

### `fnchain keys revoke`

Revoke a key. Calls with it stop working at once. Needs approval.

Usage: `fnchain keys revoke <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Key id from fnchain keys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>keys.revoke · 1.0.0</sub>

## mcp

### `fnchain mcp list`

List apps connected over MCP or OAuth, with today's spend and limit.

Usage: `fnchain mcp list [flags]`

| Flag | |
|---|---|
| `--all` | Include disconnected apps. |

<sub>mcp.list · 1.0.0</sub>

### `fnchain mcp request`

Print how to add the Fnchain MCP server to an agent: the exact command or config for each client. Consent always happens on the website.

Usage: `fnchain mcp request [agent] [flags]`

| Argument | |
|---|---|
| `<agent>` (optional) | The client: claude-code, codex, cursor, gemini, vscode, opencode, droid, amp, cline, claude, chatgpt. Leave out to list them all. |

| Flag | |
|---|---|
| `--with-key` | Use the API key in FNCHAIN_API_KEY instead of a browser sign-in (CI and servers). |

```bash
fnchain mcp request claude-code
fnchain mcp request codex --with-key --json
```

<sub>mcp.request · 1.1.0</sub>

### `fnchain mcp limit`

Set a connection's daily spend limit in dollars, or none. Needs approval.

Usage: `fnchain mcp limit <id> <dollars> [flags]`

| Argument | |
|---|---|
| `<id>` | Connection id from fnchain mcp list. |
| `<dollars>` | Daily limit like 5 or 12.50, or none. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>mcp.limit · 1.0.0</sub>

### `fnchain mcp remove`

Disconnect an app. Its tokens stop working at once. Needs approval.

Usage: `fnchain mcp remove <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Connection id from fnchain mcp list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>mcp.remove · 1.0.0</sub>

## usage

### `fnchain usage`

Calls and credits per day, per API and per key.

Usage: `fnchain usage [flags]`

| Flag | |
|---|---|
| `--days <n>` | Days to include. Default `7`. |
| `--mode <value>` | Live or test calls. One of `live`, `test`. Default `live`. |

<sub>usage · 1.0.0</sub>

### `fnchain usage calls`

The latest calls.

Usage: `fnchain usage calls [flags]`

| Flag | |
|---|---|
| `--limit <n>` | Most calls to show. Default `20`. |
| `--mode <value>` | Live or test calls. One of `live`, `test`. Default `live`. |

<sub>usage.calls · 1.0.0</sub>

## logs

### `fnchain logs list`

Search the audit log of requests.

Usage: `fnchain logs list [flags]`

| Flag | |
|---|---|
| `--query <value>` | Text to look for (request id, path, error code). |
| `--api <value>` | Only this API id (comma-separated for several). |
| `--status <value>` | Only these status classes or codes, like 4xx or 500. |
| `--limit <n>` | Most rows to show. Default `25`. |
| `--cursor <value>` | Continue from a previous page. |
| `--all` | Every matching row, page after page, printed as it arrives (NDJSON with --json). |

```bash
fnchain logs list --status 5xx
fnchain logs list --all --json | jq -c 'select(.credits != "0")'
```

<sub>logs.list · 1.1.0</sub>

### `fnchain logs tail`

Follow requests as they happen, newest last, until Ctrl-C.

Usage: `fnchain logs tail [flags]`

| Flag | |
|---|---|
| `--query <value>` | Text to look for (request id, path, error code). |
| `--api <value>` | Only this API id (comma-separated for several). |
| `--status <value>` | Only these status classes or codes, like 4xx or 500. |
| `--lines <n>` | Recent requests to show first. Default `10`. |
| `--interval <n>` | Seconds between checks, at least 1. Default `2`. |

```bash
fnchain logs tail --status 4xx,5xx
fnchain logs tail --json | jq -c '{request_id, status}'
```

<sub>logs.tail · 1.0.0</sub>

### `fnchain logs show`

Show one request with its input and output, as kept in the audit log.

Usage: `fnchain logs show <request-id>`

| Argument | |
|---|---|
| `<request-id>` | Request id, like req_… |

<sub>logs.show · 1.0.0</sub>

## billing

### `fnchain billing status`

Plan, credits left and when they renew.

Usage: `fnchain billing status`

<sub>billing.status · 1.0.0</sub>

### `fnchain billing orders`

Plan and top-up orders.

Usage: `fnchain billing orders`

<sub>billing.orders · 1.0.0</sub>

### `fnchain billing invoices`

Invoices, newest first.

Usage: `fnchain billing invoices`

<sub>billing.invoices · 1.0.0</sub>

### `fnchain billing quote`

Price a plan for this account, with any promotion.

Usage: `fnchain billing quote <plan> [flags]`

| Argument | |
|---|---|
| `<plan>` | Plan: lite, pro, max. |

| Flag | |
|---|---|
| `--billing <value>` | Pay every month or every year. One of `month`, `year`. Default `month`. |

<sub>billing.quote · 1.0.0</sub>

### `fnchain billing plan`

Choose or change plan: approve on the website. A first plan is paid on the checkout page. Needs an approval on the website.

Usage: `fnchain billing plan <plan> [flags]`

| Argument | |
|---|---|
| `<plan>` | Plan: lite, pro, max. |

| Flag | |
|---|---|
| `--billing <value>` | Pay every month or every year. One of `month`, `year`. Default `month`. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

```bash
fnchain billing plan pro --billing year
```

<sub>billing.plan · 1.0.0</sub>

### `fnchain billing topup`

Buy credits: approve on the website, then pay on the checkout page. Needs an approval on the website.

Usage: `fnchain billing topup <credits> [flags]`

| Argument | |
|---|---|
| `<credits>` | Whole credits, like 5000 (one credit is $0.01). |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>billing.topup · 1.0.0</sub>

### `fnchain billing cancel`

Cancel the plan at the end of the period. Needs approval.

Usage: `fnchain billing cancel [flags]`

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>billing.cancel · 1.0.0</sub>

## perks

### `fnchain perks list`

Perks you picked and the ones you can pick.

Usage: `fnchain perks list`

<sub>perks.list · 1.0.0</sub>

### `fnchain perks set`

Pick your perks (replaces the current picks).

Usage: `fnchain perks set <ids...>`

| Argument | |
|---|---|
| `<ids>` (one or more) | Perk ids from fnchain perks list. |

<sub>perks.set · 1.0.0</sub>

## draws

### `fnchain draws status`

Draws left this month and how close the guaranteed reward is.

Usage: `fnchain draws status`

<sub>draws.status · 1.0.0</sub>

### `fnchain draws pull`

Use draws. Results are rolled on the server.

Usage: `fnchain draws pull [flags]`

| Flag | |
|---|---|
| `--count <n>` | How many draws to use. Default `1`. |

<sub>draws.pull · 1.0.0</sub>

### `fnchain draws history`

Past draws, newest first.

Usage: `fnchain draws history`

<sub>draws.history · 1.0.0</sub>

## jackpot

### `fnchain jackpot`

Free jackpot: what is left in each pot and when you can spin.

Usage: `fnchain jackpot`

<sub>jackpot · 1.0.0</sub>

### `fnchain jackpot spin`

Spin the free jackpot for the agent pot. Every spin wins credits.

Usage: `fnchain jackpot spin`

<sub>jackpot.spin · 1.0.0</sub>

## account

### `fnchain account show`

Your account: email, name, id and when it was created.

Usage: `fnchain account show`

<sub>account.show · 1.0.0</sub>

### `fnchain account passkeys list`

Passkeys that can sign in to the website.

Usage: `fnchain account passkeys list`

<sub>account.passkeys.list · 1.0.0</sub>

### `fnchain account passkeys remove`

Remove a passkey. Needs approval.

Usage: `fnchain account passkeys remove <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Passkey id from fnchain account passkeys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>account.passkeys.remove · 1.0.0</sub>

## feedback

### `fnchain feedback list`

Feedback your agents sent, as tickets with the team's replies.

Usage: `fnchain feedback list [flags]`

| Flag | |
|---|---|
| `--status <value>` | Only tickets with this status. One of `open`, `answered`, `closed`. |
| `--limit <n>` | Most tickets to show. Default `20`. |

<sub>feedback.list · 1.0.0</sub>

### `fnchain feedback show`

Read a ticket and its replies.

Usage: `fnchain feedback show <id>`

| Argument | |
|---|---|
| `<id>` | Ticket id from fnchain feedback list. |

<sub>feedback.show · 1.0.0</sub>

### `fnchain feedback reply`

Reply on a ticket. Never paste keys or secrets.

Usage: `fnchain feedback reply <id> <message...>`

| Argument | |
|---|---|
| `<id>` | Ticket id. |
| `<message>` (one or more) | Your reply. |

<sub>feedback.reply · 1.0.0</sub>

### `fnchain feedback close`

Close a ticket. A new reply opens it again.

Usage: `fnchain feedback close <id>`

| Argument | |
|---|---|
| `<id>` | Ticket id. |

<sub>feedback.close · 1.0.0</sub>

## approvals

### `fnchain approvals list`

Approval requests and what happened to them.

Usage: `fnchain approvals list`

<sub>approvals.list · 1.0.0</sub>

### `fnchain approvals wait`

Wait until a request is approved or denied. Exit 0 when approved.

Usage: `fnchain approvals wait <id>`

| Argument | |
|---|---|
| `<id>` | Approval id. |

<sub>approvals.wait · 1.0.0</sub>

### `fnchain approvals cancel`

Cancel a request so it can no longer be used.

Usage: `fnchain approvals cancel <id>`

| Argument | |
|---|---|
| `<id>` | Approval id. |

<sub>approvals.cancel · 1.0.0</sub>

## salt

### `fnchain salt create2`

Find a CREATE2 salt that gives a contract address with leading zeros or a pattern. Runs on this machine, free.

Usage: `fnchain salt create2 --deployer <value> [flags]`

| Flag | |
|---|---|
| `--deployer <value>` | The address that calls CREATE2 (the factory). Required. |
| `--init-code-hash <value>` | keccak256 of the contract's init code (32 bytes of hex). |
| `--init-code <value>` | The init code as hex; hashed here, so use it instead of --init-code-hash. |
| `--prefix <value>` | Hex the address starts with, like dead or 0000. |
| `--suffix <value>` | Hex the address ends with. |
| `--leading-zero-bytes <n>` | The address starts with this many zero bytes (each one is 256 times more work). |
| `--salt-prefix <value>` | Up to 24 bytes of hex the salt starts with. Fixes the search, so the same flags give the same result with --threads 1. Random when omitted. |
| `--threads <n>` | Worker threads. Default: one per CPU core. |
| `--max-attempts <n>` | Give up after this many attempts, in total. |
| `--timeout <n>` | Give up after this many seconds. |

```bash
fnchain salt create2 --deployer 0x4e59b44847b379578588920cA78FbF26c0B4956C --init-code-hash 0x… --leading-zero-bytes 3
fnchain salt create2 --deployer 0x… --init-code-hash 0x… --prefix dead --json
```

<sub>salt.create2 · 1.0.0</sub>

### `fnchain salt create3`

Find a CREATE3 salt: the same vanity address on every chain, whatever the contract's code. Runs on this machine, free.

Usage: `fnchain salt create3 --deployer <value> [flags]`

| Flag | |
|---|---|
| `--deployer <value>` | The address of the CREATE3 factory (the same on every chain). Required. |
| `--prefix <value>` | Hex the address starts with, like dead or 0000. |
| `--suffix <value>` | Hex the address ends with. |
| `--leading-zero-bytes <n>` | The address starts with this many zero bytes (each one is 256 times more work). |
| `--salt-prefix <value>` | Up to 24 bytes of hex the salt starts with. Fixes the search, so the same flags give the same result with --threads 1. Random when omitted. |
| `--threads <n>` | Worker threads. Default: one per CPU core. |
| `--max-attempts <n>` | Give up after this many attempts, in total. |
| `--timeout <n>` | Give up after this many seconds. |

```bash
fnchain salt create3 --deployer 0x… --prefix 000000
```

<sub>salt.create3 · 1.0.0</sub>

## vanity

### `fnchain vanity`

Find a vanity contract address (CREATE2 or CREATE3 salt). Runs on this machine, free; no private key is involved.

Usage: `fnchain vanity --deployer <value> [flags]`

| Flag | |
|---|---|
| `--pattern <value>` | PREFIX, ...SUFFIX or PREFIX...SUFFIX in hex, like dead...beef. |
| `--method <value>` | Deployment method. One of `create2`, `create3`. Default `create3`. |
| `--deployer <value>` | The factory address that deploys the contract. Required. |
| `--init-code-hash <value>` | create2 only: keccak256 of the init code (32 bytes of hex). |
| `--init-code <value>` | create2 only: the init code as hex, hashed here. |
| `--prefix <value>` | Hex the address starts with, like dead or 0000. |
| `--suffix <value>` | Hex the address ends with. |
| `--leading-zero-bytes <n>` | The address starts with this many zero bytes (each one is 256 times more work). |
| `--salt-prefix <value>` | Up to 24 bytes of hex the salt starts with. Fixes the search, so the same flags give the same result with --threads 1. Random when omitted. |
| `--threads <n>` | Worker threads. Default: one per CPU core. |
| `--max-attempts <n>` | Give up after this many attempts, in total. |
| `--timeout <n>` | Give up after this many seconds. |

```bash
fnchain vanity --deployer 0x… --pattern c0ffee
fnchain vanity --method create2 --deployer 0x… --init-code-hash 0x… --pattern 0000...ff --threads 4 --timeout 600
```

<sub>vanity · 1.0.0</sub>

## zk

### `fnchain zk prove`

Make a ZK proof on this machine, free. The local prover is not released yet.

Usage: `fnchain zk prove [flags]`

| Flag | |
|---|---|
| `--circuit <value>` | Path to the circuit (Circom, Noir or SP1 project). |
| `--input <value>` | Path to the input file. |

<sub>zk.prove · 1.0.0</sub>

## completion

### `fnchain completion`

Print a shell completion script.

Usage: `fnchain completion <shell>`

| Argument | |
|---|---|
| `<shell>` | bash, zsh, fish or powershell. |

```bash
eval "$(fnchain completion bash)"
```

<sub>completion · 1.0.0</sub>
