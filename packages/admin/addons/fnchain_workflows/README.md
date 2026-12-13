# fnchain_workflows

Rules that agents and schedules run on platform accounts and leads, with an audit trail. There is no human staff ([DEC-025](../../../../governance/decisions/DEC-025-odoo-scope-no-hr-agentic-workflow.md)), so the work is done by agentic workflows that operate Odoo through its external API ([ADR-023](../../../../governance/adrs/ADR-023-admin-on-odoo.md)). Odoo Community has no helpdesk, dunning or workflow engine for this, so this addon is the small layer we code ourselves.

Depends on `fnchain_admin`, `crm` and `mail`. Install it after `fnchain_admin`.

## Models

| Model | Purpose |
|---|---|
| `fnchain.workflow` | A rule: trigger, model, domain, action, template, cooldown, limits, `dry_run` |
| `fnchain.workflow.run` | One execution: started, finished, matched, acted, skipped, errors, held, dry run |
| `fnchain.workflow.run.line` | One line per record touched: model, res_id, outcome (`sent`, `skipped`, `error`), message |
| `fnchain.workflow.engine` | Abstract model with the engine and the methods agents call |

Runs and lines are the audit trail. Code and the UI never delete them (`unlink` raises), and nobody has delete access on them.

## How a run works

1. Parse the stored domain with `ast.literal_eval` and validate it (`lib/domains.py`). It must be a list of `(field, operator, value)` terms with plain literal values, plus `&`, `|`, `!`. Anything else is rejected when the workflow is saved and again at run time. No `safe_eval`, no `eval`.
2. Date values can be `"@days_ago:N"` or `"@days_ahead:N"`. They are replaced with a UTC datetime before searching.
3. For `credits_threshold > 0` on accounts, keep only accounts whose `credits_left` is under that share of the plan's monthly credits.
4. Drop records inside `cooldown_days` or past `max_per_record`, counting earlier lines with outcome `sent` for the same workflow and record.
5. Act on at most `max_per_run` records. The rest are counted as `held` and get no line.
6. Each record runs in a savepoint. A failure becomes a line with outcome `error` and raises the run's `errors` count. A bad domain becomes a run with `errors = 1` and a message. The run never raises for a bad record.

With `dry_run` on, a run only writes lines with outcome `skipped` and message `dry run`. No mail, activity, stage change or tag happens, and dry-run lines do not start a cooldown. A new rule is always created with `dry_run` on. The founder turns it off per workflow.

### Actions

- `send_mail`: sends the `mail.template` to the account's partner (the template model decides the target: `res.partner`, `crm.lead` or the matched model). The mail is queued, not sent inline.
- `create_activity`: a to-do on the lead for `activity_user_id`, else the lead owner, else the calling user.
- `move_stage`: moves the lead to the stage with external id `stage_xmlid`.
- `tag`: adds the `crm.tag` named `tag_name`, creating it if missing. `tag_name` also runs as an extra step after any other action when set.

Actions write with `sudo()` so a restricted agent user does not need write rights on leads and tags. The audit trail records every one.

## Seed workflows

All seeds are `active` and `dry_run`. Mail templates are plain English and signed "Fnchain".

| Code | Matches | Action | Limits |
|---|---|---|---|
| `stuck_key_created` | Lead in "Key created" for over 3 days, no `last_call_at` | Email "Make your first call" with `https://mcp.YOUR_DOMAIN/mcp` and `https://YOUR_DOMAIN/docs` | once per account |
| `stuck_new_signup` | Lead in "New signup" for over 2 days, `active_keys = 0` | Email on creating a key | once per account |
| `past_due_dunning` | Account status `past_due` | Email to update payment | every 3 days, 3 emails in total |
| `canceled_followup` | Account status `canceled` | Activity "Ask why they left" and tag `churned` | once per account |
| `low_credits` | Active account under 10% of plan credits | Email | once per 30 days |

Stage matching uses the stage names from `fnchain_admin` ("New signup", "Key created"). If a stage is renamed, update the domain.

### Plan credits

`low_credits` needs the monthly credits per plan. The addon cannot read `packages/pricing/plans.json` at runtime, so the values live in the system parameter `fnchain.plan_credits`:

```json
{"lite": 3000, "pro": 20000, "max": 100000}
```

**These mirror `credits_month` in `packages/pricing/plans.json` and must be updated together with it** (Settings, Technical, System Parameters). The seed is `noupdate`, so a module upgrade does not overwrite an edited value. Values are whole credits (one credit is USD 0.01, ADR-029). A database seeded before ADR-029 holds the old values (`3000000`, …) and must be edited by hand to the ones above; the platform sends `credits_left` and order `credits` as whole credits.

## Scheduler

One cron, "Fnchain: run scheduled workflows", runs hourly and calls `fnchain.workflow.engine.run_scheduled()`: every active workflow with trigger `schedule`. Workflows with trigger `manual` or `event` run only when called (button or API).

## Agent API

Agents use Odoo's external JSON-RPC (`/jsonrpc`) with a dedicated user and an API key. There is no custom auth layer. Public methods on `fnchain.workflow.engine` return plain dicts:

| Method | Returns |
|---|---|
| `run_by_code(code, dry_run=None)` | The run: counts, `dry_run`, message. `dry_run=True` forces a dry run. `False` or `None` keeps the workflow setting, so an agent cannot switch a workflow from dry run to live. |
| `list_runs(limit=20)` | Latest runs, newest first (max 200) |
| `summary()` | Active and live workflow counts, runs and errors in the last 24 hours, accounts by status, last run per workflow |

Only users in `Fnchain Agent` or sales managers can call them. For anything else, use `execute_kw` on the models directly (`fnchain.account`, `crm.lead`, `fnchain.order`).

### Create the agent user

1. Settings, Users, New. Name "Fnchain agent", login `agent@<your domain>`. Set no password.
2. In Access Rights, tick only `Fnchain Agent`. It implies Internal User and nothing else.
3. Log in as that user once, open Preferences, Account Security, New API Key. Name it, copy the key, and store it in the agent's secret store. It is shown once.

`Fnchain Agent` can read accounts, orders, leads, stages, tags and templates, create and edit mail activities, and read, create and edit workflows, runs and lines. It cannot delete, and has no settings access.

### Example

```python
import requests

URL, DB, LOGIN, KEY = "https://odoo.YOUR_DOMAIN/jsonrpc", "fnchain", "agent@YOUR_DOMAIN", "<api key>"

def call(service, method, *args):
    r = requests.post(URL, json={"jsonrpc": "2.0", "method": "call", "id": 1,
                                 "params": {"service": service, "method": method, "args": args}})
    r.raise_for_status(); body = r.json()
    if "error" in body: raise RuntimeError(body["error"]["data"]["message"])
    return body["result"]

uid = call("common", "login", DB, LOGIN, KEY)
run = call("object", "execute_kw", DB, uid, KEY, "fnchain.workflow.engine", "run_by_code", ["past_due_dunning"], {"dry_run": True})
print(run)
```

```bash
curl -s https://odoo.YOUR_DOMAIN/jsonrpc -H 'Content-Type: application/json' -d '{
  "jsonrpc": "2.0", "method": "call", "id": 1,
  "params": {"service": "object", "method": "execute_kw",
    "args": ["fnchain", 2, "<api key>", "fnchain.workflow.engine", "summary", [], {}]}}'
```

(`2` is the agent user id. Get it with the `common.login` call above.)

## Security

| Group | Workflows | Runs and lines |
|---|---|---|
| Internal user | read | read |
| Fnchain Agent | read, write, create | read, write, create |
| Sales manager | full | read, write, create |

No group can delete runs or lines.

## Tests

- `lib/test_domains.py`: pure Python, no Odoo. Run `python3 -m unittest discover -s packages/admin/addons/fnchain_workflows/lib -p "test_*.py"` from the repo root.
- `tests/test_workflow_engine.py`: Odoo `TransactionCase` (unsafe domains, dry run writes no mail, cooldown, max per run, max per record, actions, access). Run with `odoo -d <db> -i fnchain_workflows --test-tags /fnchain_workflows --stop-after-init`.

## Menu

Fnchain, Workflows: Workflows (list and form with "Run now" and "Run as dry run") and Runs (read-only list and form with a Lines tab; filters Failed runs, Today, Live runs).
