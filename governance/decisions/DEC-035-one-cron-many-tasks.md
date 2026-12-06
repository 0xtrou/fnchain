# DEC-035 · One cron trigger, many tasks

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: none
- Depends on: DEC-034, MEM-018

## Decision
The founder asked to keep the platform on a single cron: "gộp 1 billing cron, cho nhiều task_id đi em". The account's cron triggers are shared with other projects (MEM-018).

- **One trigger:** `*/15 * * * *` on `snapfzz-billing-billing`. No other platform Worker declares `[triggers]`.
- **Tasks by id:** `packages/billing/core/src/tasks.rs` lists every periodic task:
  - each task has a stable `task_id` (`<domain>.<name>`, never renamed) and an interval `every_min` that is a multiple of 15;
  - a tick runs the tasks due at its scheduled time, in list order;
  - a failing task is logged as `task_failed` with its `task_id`, and the next task still runs.
- **Today:** `billing.periods` (yearly months and lapsed plans) and `billing.odoo_flush` (events to Odoo) run every 15 minutes.
- **Manual runs:** signed `GET /internal/tasks` lists the tasks and `POST /internal/tasks/{task_id}` runs one. This replaces `POST /internal/billing/run-periods`.
- **Other domains:** a periodic job for another domain is still an entry in this list. Its runner calls that domain's Worker with a signed internal request, so the domain keeps writing only its own stores.

## Consequences
- Adding a periodic job never needs a cron slot.
- The finest schedule is 15 minutes. A job that needs a shorter interval needs its own decision.
- The founder deleted `gumpbox-console` (2 cron triggers) on 2026-12-05. That freed the slot for the billing cron on Workers Free.
