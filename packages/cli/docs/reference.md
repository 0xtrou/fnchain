# snapfzz CLI reference (0.1.6)

<!-- Generated from the command registry by packages/cli/scripts/docs.ts. Do not edit: run `bun run docs:build`. -->

Install with `npm install -g @snapfzz/cli`, then run `snapfzz auth login`.

## Commands

| Command | What it does |
|---|---|
| [`auth login`](#snapfzz-auth-login) | Sign in with a one-time code entered on the website, and keep the sign-in in your OS credential store. |
| [`auth logout`](#snapfzz-auth-logout) | Sign out: revoke the CLI's tokens and remove them from this machine. |
| [`auth status`](#snapfzz-auth-status) | Show who is signed in, how, until when, and the plan. |
| [`search`](#snapfzz-search) | Find live APIs and free local tools by what they do. Full-text: ids, names, descriptions, input fields and chain names; plurals and typos are fine. |
| [`describe`](#snapfzz-describe) | Show an API's route, price, input fields and an example. |
| [`call`](#snapfzz-call) | Call an API with JSON input and print its output. |
| [`pricing`](#snapfzz-pricing) | Show plans, prices and top-up rates. |
| [`status`](#snapfzz-status) | Show the link to the public status page. |
| [`jobs list`](#snapfzz-jobs-list) | List your recent jobs (queued APIs). |
| [`jobs show`](#snapfzz-jobs-show) | Show a job: status, summary and result file. |
| [`jobs result`](#snapfzz-jobs-result) | Download the result file of a finished job. |
| [`jobs cancel`](#snapfzz-jobs-cancel) | Cancel a queued or running job. A cancelled job costs nothing. |
| [`keys list`](#snapfzz-keys-list) | List API keys. |
| [`keys create`](#snapfzz-keys-create) | Create an API key. Needs your approval on the website. |
| [`keys roll`](#snapfzz-keys-roll) | Replace a key's secret. The old secret stops working at once. Needs approval. |
| [`keys revoke`](#snapfzz-keys-revoke) | Revoke a key. Calls with it stop working at once. Needs approval. |
| [`mcp list`](#snapfzz-mcp-list) | List apps connected over MCP or OAuth, with today's spend and limit. |
| [`mcp request`](#snapfzz-mcp-request) | Print how to add the Snapfzz MCP server to an agent: the exact command or config for each client. Consent always happens on the website. |
| [`mcp limit`](#snapfzz-mcp-limit) | Set a connection's daily spend limit in dollars, or none. Needs approval. |
| [`mcp remove`](#snapfzz-mcp-remove) | Disconnect an app. Its tokens stop working at once. Needs approval. |
| [`usage`](#snapfzz-usage) | Calls and credits per day, per API and per key. |
| [`usage calls`](#snapfzz-usage-calls) | The latest calls. |
| [`logs list`](#snapfzz-logs-list) | Search the audit log of requests. |
| [`logs tail`](#snapfzz-logs-tail) | Follow requests as they happen, newest last, until Ctrl-C. |
| [`logs show`](#snapfzz-logs-show) | Show one request with its input and output, as kept in the audit log. |
| [`billing status`](#snapfzz-billing-status) | Plan, credits left and when they renew. |
| [`billing orders`](#snapfzz-billing-orders) | Plan and top-up orders. |
| [`billing invoices`](#snapfzz-billing-invoices) | Invoices, newest first. |
| [`billing quote`](#snapfzz-billing-quote) | Price a plan for this account, with any promotion. |
| [`billing plan`](#snapfzz-billing-plan) | Choose or change plan: approve on the website. A first plan is paid on the checkout page. |
| [`billing topup`](#snapfzz-billing-topup) | Buy credits: approve on the website, then pay on the checkout page. |
| [`billing cancel`](#snapfzz-billing-cancel) | Cancel the plan at the end of the period. Needs approval. |
| [`perks list`](#snapfzz-perks-list) | Perks you picked and the ones you can pick. |
| [`perks set`](#snapfzz-perks-set) | Pick your perks (replaces the current picks). |
| [`draws status`](#snapfzz-draws-status) | Draws left this month and how close the guaranteed reward is. |
| [`draws pull`](#snapfzz-draws-pull) | Use draws. Results are rolled on the server. |
| [`draws history`](#snapfzz-draws-history) | Past draws, newest first. |
| [`jackpot`](#snapfzz-jackpot) | Free jackpot: what is left in each pot and when you can spin. |
| [`jackpot spin`](#snapfzz-jackpot-spin) | Spin the free jackpot for the agent pot. Every spin wins credits. |
| [`account show`](#snapfzz-account-show) | Your account: email, name, id and when it was created. |
| [`account passkeys list`](#snapfzz-account-passkeys-list) | Passkeys that can sign in to the website. |
| [`account passkeys remove`](#snapfzz-account-passkeys-remove) | Remove a passkey. Needs approval. |
| [`feedback list`](#snapfzz-feedback-list) | Feedback your agents sent, as tickets with the team's replies. |
| [`feedback show`](#snapfzz-feedback-show) | Read a ticket and its replies. |
| [`feedback reply`](#snapfzz-feedback-reply) | Reply on a ticket. Never paste keys or secrets. |
| [`feedback close`](#snapfzz-feedback-close) | Close a ticket. A new reply opens it again. |
| [`approvals list`](#snapfzz-approvals-list) | Approval requests and what happened to them. |
| [`approvals wait`](#snapfzz-approvals-wait) | Wait until a request is approved or denied. Exit 0 when approved. |
| [`approvals cancel`](#snapfzz-approvals-cancel) | Cancel a request so it can no longer be used. |
| [`salt create2`](#snapfzz-salt-create2) | Find a CREATE2 salt that gives a contract address with leading zeros or a pattern. Runs on this machine, free. |
| [`salt create3`](#snapfzz-salt-create3) | Find a CREATE3 salt: the same vanity address on every chain, whatever the contract's code. Runs on this machine, free. |
| [`vanity`](#snapfzz-vanity) | Find a vanity contract address (CREATE2 or CREATE3 salt). Runs on this machine, free; no private key is involved. |
| [`zk prove`](#snapfzz-zk-prove) | Make a ZK proof on this machine, free. The local prover is not released yet. |
| [`completion`](#snapfzz-completion) | Print a shell completion script. |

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
| `SNAPFZZ_TOKEN` | A CLI access token to use instead of the credential store (CI). Never refreshed or saved. |
| `SNAPFZZ_API_KEY` | An API key for `snapfzz call` and `snapfzz jobs`; no sign-in or credential store needed (CI, containers). Otherwise they use your sign-in. |
| `SNAPFZZ_ENV=local` | Use the local development stack. |
| `SNAPFZZ_*_ORIGIN`, `SNAPFZZ_MCP_URL` | Point one service elsewhere (https only; a warning is printed for hosts outside snapfzz.com). |
| `SNAPFZZ_NO_BROWSER` | Never open a browser; print links instead. |
| `SNAPFZZ_NO_CACHE` | Do not cache the public API list on disk. |
| `NO_COLOR`, `FORCE_COLOR` | Turn colour off or on. |

## auth

### `snapfzz auth login`

Sign in with a one-time code entered on the website, and keep the sign-in in your OS credential store.

Usage: `snapfzz auth login [flags]`

| Flag | |
|---|---|
| `--no-browser` | Print the link instead of opening a browser. |
| `--loopback` | Sign in with a redirect to this machine instead of a code. |

```bash
snapfzz auth login
snapfzz auth login --no-browser
```

<sub>auth.login · 1.1.1</sub>

### `snapfzz auth logout`

Sign out: revoke the CLI's tokens and remove them from this machine.

Usage: `snapfzz auth logout`

<sub>auth.logout · 1.0.0</sub>

### `snapfzz auth status`

Show who is signed in, how, until when, and the plan.

Usage: `snapfzz auth status`

<sub>auth.status · 1.0.0</sub>

## search

### `snapfzz search`

Find live APIs and free local tools by what they do. Full-text: ids, names, descriptions, input fields and chain names; plurals and typos are fine.

Usage: `snapfzz search [query...] [flags]`

| Argument | |
|---|---|
| `<query>` (optional) (one or more) | Words to look for, like 'swap quote' or 'decode tx'. Leave out or * to list everything. |

| Flag | |
|---|---|
| `--limit <n>` | Most results to show, 1 to 100. Default `20`. |
| `--offset <n>` | Skip this many results (the next_offset of the previous page). Default `0`. |
| `--chain <value>` | Keep one chain: evm, solana, ton, sui, bitcoin or multi (ethereum, btc work too). |

```bash
snapfzz search decode transaction
snapfzz search liquidation price --json
snapfzz search --chain evm --limit 100
```

<sub>search · 1.1.0</sub>

## describe

### `snapfzz describe`

Show an API's route, price, input fields and an example.

Usage: `snapfzz describe <api>`

| Argument | |
|---|---|
| `<api>` | API id, like evm.tx.decode. |

```bash
snapfzz describe evm.amm.quote
```

<sub>describe · 1.0.0</sub>

## call

### `snapfzz call`

Call an API with JSON input and print its output.

Usage: `snapfzz call <api> [flags]`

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
| `--api-version <value>` | Major version to call (Snapfzz-Version header). |

```bash
snapfzz call evm.amm.quote --data '{"model":"constant_product","amount_in":"1000","reserve_in":"10000","reserve_out":"10000"}'
snapfzz call evm.tx.decode --batch txs.ndjson --concurrency 8 > decoded.ndjson
```

<sub>call · 1.1.0</sub>

## pricing

### `snapfzz pricing`

Show plans, prices and top-up rates.

Usage: `snapfzz pricing`

<sub>pricing · 1.0.0</sub>

## status

### `snapfzz status`

Show the link to the public status page.

Usage: `snapfzz status`

<sub>status · 2.0.0</sub>

## jobs

### `snapfzz jobs list`

List your recent jobs (queued APIs).

Usage: `snapfzz jobs list [flags]`

| Flag | |
|---|---|
| `--limit <n>` | Most jobs to show. Default `20`. |

<sub>jobs.list · 1.0.0</sub>

### `snapfzz jobs show`

Show a job: status, summary and result file.

Usage: `snapfzz jobs show <id> [flags]`

| Argument | |
|---|---|
| `<id>` | The job id, like job_6g2R3Lcc9s3zhxIE5nk7vk. |

| Flag | |
|---|---|
| `--wait` | Wait until the job has finished. |
| `--timeout <n>` | Seconds to wait at most with --wait. Default `600`. |

```bash
snapfzz jobs show job_6g2R3Lcc9s3zhxIE5nk7vk --wait
```

<sub>jobs.show · 1.0.0</sub>

### `snapfzz jobs result`

Download the result file of a finished job.

Usage: `snapfzz jobs result <id> [flags]`

| Argument | |
|---|---|
| `<id>` | The job id. |

| Flag | |
|---|---|
| `--out <value>` | Write the file here instead of to standard output. |

```bash
snapfzz jobs result job_6g2R3Lcc9s3zhxIE5nk7vk --out claims.ndjson
```

<sub>jobs.result · 1.0.0</sub>

### `snapfzz jobs cancel`

Cancel a queued or running job. A cancelled job costs nothing.

Usage: `snapfzz jobs cancel <id>`

| Argument | |
|---|---|
| `<id>` | The job id. |

<sub>jobs.cancel · 1.0.0</sub>

## keys

### `snapfzz keys list`

List API keys.

Usage: `snapfzz keys list [flags]`

| Flag | |
|---|---|
| `--all` | Include revoked keys. |

<sub>keys.list · 1.0.0</sub>

### `snapfzz keys create`

Create an API key. Needs your approval on the website. Needs an approval on the website.

Usage: `snapfzz keys create <name> [flags]`

| Argument | |
|---|---|
| `<name>` | A name you will recognise, like 'prod bot'. |

| Flag | |
|---|---|
| `--mode <value>` | live spends credits; test answers from test credits. One of `live`, `test`. Default `test`. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

```bash
snapfzz keys create 'prod bot' --mode live
```

<sub>keys.create · 1.0.0</sub>

### `snapfzz keys roll`

Replace a key's secret. The old secret stops working at once. Needs approval.

Usage: `snapfzz keys roll <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Key id from snapfzz keys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>keys.roll · 1.0.0</sub>

### `snapfzz keys revoke`

Revoke a key. Calls with it stop working at once. Needs approval.

Usage: `snapfzz keys revoke <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Key id from snapfzz keys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>keys.revoke · 1.0.0</sub>

## mcp

### `snapfzz mcp list`

List apps connected over MCP or OAuth, with today's spend and limit.

Usage: `snapfzz mcp list [flags]`

| Flag | |
|---|---|
| `--all` | Include disconnected apps. |

<sub>mcp.list · 1.0.0</sub>

### `snapfzz mcp request`

Print how to add the Snapfzz MCP server to an agent: the exact command or config for each client. Consent always happens on the website.

Usage: `snapfzz mcp request [agent] [flags]`

| Argument | |
|---|---|
| `<agent>` (optional) | The client: claude-code, codex, cursor, gemini, vscode, opencode, droid, amp, cline, claude, chatgpt. Leave out to list them all. |

| Flag | |
|---|---|
| `--with-key` | Use the API key in SNAPFZZ_API_KEY instead of a browser sign-in (CI and servers). |

```bash
snapfzz mcp request claude-code
snapfzz mcp request codex --with-key --json
```

<sub>mcp.request · 1.1.0</sub>

### `snapfzz mcp limit`

Set a connection's daily spend limit in dollars, or none. Needs approval.

Usage: `snapfzz mcp limit <id> <dollars> [flags]`

| Argument | |
|---|---|
| `<id>` | Connection id from snapfzz mcp list. |
| `<dollars>` | Daily limit like 5 or 12.50, or none. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>mcp.limit · 1.0.0</sub>

### `snapfzz mcp remove`

Disconnect an app. Its tokens stop working at once. Needs approval.

Usage: `snapfzz mcp remove <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Connection id from snapfzz mcp list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>mcp.remove · 1.0.0</sub>

## usage

### `snapfzz usage`

Calls and credits per day, per API and per key.

Usage: `snapfzz usage [flags]`

| Flag | |
|---|---|
| `--days <n>` | Days to include. Default `7`. |
| `--mode <value>` | Live or test calls. One of `live`, `test`. Default `live`. |

<sub>usage · 1.0.0</sub>

### `snapfzz usage calls`

The latest calls.

Usage: `snapfzz usage calls [flags]`

| Flag | |
|---|---|
| `--limit <n>` | Most calls to show. Default `20`. |
| `--mode <value>` | Live or test calls. One of `live`, `test`. Default `live`. |

<sub>usage.calls · 1.0.0</sub>

## logs

### `snapfzz logs list`

Search the audit log of requests.

Usage: `snapfzz logs list [flags]`

| Flag | |
|---|---|
| `--query <value>` | Text to look for (request id, path, error code). |
| `--api <value>` | Only this API id (comma-separated for several). |
| `--status <value>` | Only these status classes or codes, like 4xx or 500. |
| `--limit <n>` | Most rows to show. Default `25`. |
| `--cursor <value>` | Continue from a previous page. |
| `--all` | Every matching row, page after page, printed as it arrives (NDJSON with --json). |

```bash
snapfzz logs list --status 5xx
snapfzz logs list --all --json | jq -c 'select(.credits != "0")'
```

<sub>logs.list · 1.1.0</sub>

### `snapfzz logs tail`

Follow requests as they happen, newest last, until Ctrl-C.

Usage: `snapfzz logs tail [flags]`

| Flag | |
|---|---|
| `--query <value>` | Text to look for (request id, path, error code). |
| `--api <value>` | Only this API id (comma-separated for several). |
| `--status <value>` | Only these status classes or codes, like 4xx or 500. |
| `--lines <n>` | Recent requests to show first. Default `10`. |
| `--interval <n>` | Seconds between checks, at least 1. Default `2`. |

```bash
snapfzz logs tail --status 4xx,5xx
snapfzz logs tail --json | jq -c '{request_id, status}'
```

<sub>logs.tail · 1.0.0</sub>

### `snapfzz logs show`

Show one request with its input and output, as kept in the audit log.

Usage: `snapfzz logs show <request-id>`

| Argument | |
|---|---|
| `<request-id>` | Request id, like req_… |

<sub>logs.show · 1.0.0</sub>

## billing

### `snapfzz billing status`

Plan, credits left and when they renew.

Usage: `snapfzz billing status`

<sub>billing.status · 1.0.0</sub>

### `snapfzz billing orders`

Plan and top-up orders.

Usage: `snapfzz billing orders`

<sub>billing.orders · 1.0.0</sub>

### `snapfzz billing invoices`

Invoices, newest first.

Usage: `snapfzz billing invoices`

<sub>billing.invoices · 1.0.0</sub>

### `snapfzz billing quote`

Price a plan for this account, with any promotion.

Usage: `snapfzz billing quote <plan> [flags]`

| Argument | |
|---|---|
| `<plan>` | Plan: lite, pro, max. |

| Flag | |
|---|---|
| `--billing <value>` | Pay every month or every year. One of `month`, `year`. Default `month`. |

<sub>billing.quote · 1.0.0</sub>

### `snapfzz billing plan`

Choose or change plan: approve on the website. A first plan is paid on the checkout page. Needs an approval on the website.

Usage: `snapfzz billing plan <plan> [flags]`

| Argument | |
|---|---|
| `<plan>` | Plan: lite, pro, max. |

| Flag | |
|---|---|
| `--billing <value>` | Pay every month or every year. One of `month`, `year`. Default `month`. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

```bash
snapfzz billing plan pro --billing year
```

<sub>billing.plan · 1.0.0</sub>

### `snapfzz billing topup`

Buy credits: approve on the website, then pay on the checkout page. Needs an approval on the website.

Usage: `snapfzz billing topup <credits> [flags]`

| Argument | |
|---|---|
| `<credits>` | Whole credits, like 5000 (one credit is $0.01). |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>billing.topup · 1.0.0</sub>

### `snapfzz billing cancel`

Cancel the plan at the end of the period. Needs approval.

Usage: `snapfzz billing cancel [flags]`

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>billing.cancel · 1.0.0</sub>

## perks

### `snapfzz perks list`

Perks you picked and the ones you can pick.

Usage: `snapfzz perks list`

<sub>perks.list · 1.0.0</sub>

### `snapfzz perks set`

Pick your perks (replaces the current picks).

Usage: `snapfzz perks set <ids...>`

| Argument | |
|---|---|
| `<ids>` (one or more) | Perk ids from snapfzz perks list. |

<sub>perks.set · 1.0.0</sub>

## draws

### `snapfzz draws status`

Draws left this month and how close the guaranteed reward is.

Usage: `snapfzz draws status`

<sub>draws.status · 1.0.0</sub>

### `snapfzz draws pull`

Use draws. Results are rolled on the server.

Usage: `snapfzz draws pull [flags]`

| Flag | |
|---|---|
| `--count <n>` | How many draws to use. Default `1`. |

<sub>draws.pull · 1.0.0</sub>

### `snapfzz draws history`

Past draws, newest first.

Usage: `snapfzz draws history`

<sub>draws.history · 1.0.0</sub>

## jackpot

### `snapfzz jackpot`

Free jackpot: what is left in each pot and when you can spin.

Usage: `snapfzz jackpot`

<sub>jackpot · 1.0.0</sub>

### `snapfzz jackpot spin`

Spin the free jackpot for the agent pot. Every spin wins credits.

Usage: `snapfzz jackpot spin`

<sub>jackpot.spin · 1.0.0</sub>

## account

### `snapfzz account show`

Your account: email, name, id and when it was created.

Usage: `snapfzz account show`

<sub>account.show · 1.0.0</sub>

### `snapfzz account passkeys list`

Passkeys that can sign in to the website.

Usage: `snapfzz account passkeys list`

<sub>account.passkeys.list · 1.0.0</sub>

### `snapfzz account passkeys remove`

Remove a passkey. Needs approval.

Usage: `snapfzz account passkeys remove <id> [flags]`

| Argument | |
|---|---|
| `<id>` | Passkey id from snapfzz account passkeys list. |

With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.

<sub>account.passkeys.remove · 1.0.0</sub>

## feedback

### `snapfzz feedback list`

Feedback your agents sent, as tickets with the team's replies.

Usage: `snapfzz feedback list [flags]`

| Flag | |
|---|---|
| `--status <value>` | Only tickets with this status. One of `open`, `answered`, `closed`. |
| `--limit <n>` | Most tickets to show. Default `20`. |

<sub>feedback.list · 1.0.0</sub>

### `snapfzz feedback show`

Read a ticket and its replies.

Usage: `snapfzz feedback show <id>`

| Argument | |
|---|---|
| `<id>` | Ticket id from snapfzz feedback list. |

<sub>feedback.show · 1.0.0</sub>

### `snapfzz feedback reply`

Reply on a ticket. Never paste keys or secrets.

Usage: `snapfzz feedback reply <id> <message...>`

| Argument | |
|---|---|
| `<id>` | Ticket id. |
| `<message>` (one or more) | Your reply. |

<sub>feedback.reply · 1.0.0</sub>

### `snapfzz feedback close`

Close a ticket. A new reply opens it again.

Usage: `snapfzz feedback close <id>`

| Argument | |
|---|---|
| `<id>` | Ticket id. |

<sub>feedback.close · 1.0.0</sub>

## approvals

### `snapfzz approvals list`

Approval requests and what happened to them.

Usage: `snapfzz approvals list`

<sub>approvals.list · 1.0.0</sub>

### `snapfzz approvals wait`

Wait until a request is approved or denied. Exit 0 when approved.

Usage: `snapfzz approvals wait <id>`

| Argument | |
|---|---|
| `<id>` | Approval id. |

<sub>approvals.wait · 1.0.0</sub>

### `snapfzz approvals cancel`

Cancel a request so it can no longer be used.

Usage: `snapfzz approvals cancel <id>`

| Argument | |
|---|---|
| `<id>` | Approval id. |

<sub>approvals.cancel · 1.0.0</sub>

## salt

### `snapfzz salt create2`

Find a CREATE2 salt that gives a contract address with leading zeros or a pattern. Runs on this machine, free.

Usage: `snapfzz salt create2 --deployer <value> [flags]`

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
snapfzz salt create2 --deployer 0x4e59b44847b379578588920cA78FbF26c0B4956C --init-code-hash 0x… --leading-zero-bytes 3
snapfzz salt create2 --deployer 0x… --init-code-hash 0x… --prefix dead --json
```

<sub>salt.create2 · 1.0.0</sub>

### `snapfzz salt create3`

Find a CREATE3 salt: the same vanity address on every chain, whatever the contract's code. Runs on this machine, free.

Usage: `snapfzz salt create3 --deployer <value> [flags]`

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
snapfzz salt create3 --deployer 0x… --prefix 000000
```

<sub>salt.create3 · 1.0.0</sub>

## vanity

### `snapfzz vanity`

Find a vanity contract address (CREATE2 or CREATE3 salt). Runs on this machine, free; no private key is involved.

Usage: `snapfzz vanity --deployer <value> [flags]`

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
snapfzz vanity --deployer 0x… --pattern c0ffee
snapfzz vanity --method create2 --deployer 0x… --init-code-hash 0x… --pattern 0000...ff --threads 4 --timeout 600
```

<sub>vanity · 1.0.0</sub>

## zk

### `snapfzz zk prove`

Make a ZK proof on this machine, free. The local prover is not released yet.

Usage: `snapfzz zk prove [flags]`

| Flag | |
|---|---|
| `--circuit <value>` | Path to the circuit (Circom, Noir or SP1 project). |
| `--input <value>` | Path to the input file. |

<sub>zk.prove · 1.0.0</sub>

## completion

### `snapfzz completion`

Print a shell completion script.

Usage: `snapfzz completion <shell>`

| Argument | |
|---|---|
| `<shell>` | bash, zsh, fish or powershell. |

```bash
eval "$(snapfzz completion bash)"
```

<sub>completion · 1.0.0</sub>
