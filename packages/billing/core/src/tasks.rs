//! Scheduled tasks (DEC-035). The platform has one cron trigger, on the billing
//! Worker, that fires every [`TICK_MIN`] minutes. Each task has a stable
//! `task_id` and runs every `every_min` minutes, a multiple of the tick. A run
//! picks the tasks due at its scheduled time and runs them one after another,
//! so a new periodic job is a new entry here, not a new cron trigger.

/// Minutes between cron firings: the `*/15 * * * *` trigger in `wrangler.toml`.
pub const TICK_MIN: i64 = 15;

/// One periodic task, identified by `id` (`<domain>.<name>`, never renamed).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TaskSpec {
    pub id: &'static str,
    /// How often it runs, in minutes: a positive multiple of [`TICK_MIN`].
    pub every_min: i64,
}

/// Every task the cron runs, in run order.
pub const TASKS: &[TaskSpec] = &[
    // Move yearly plans into their next month and stop credits that are no longer in force.
    TaskSpec {
        id: "billing.periods",
        every_min: 15,
    },
    // Send queued account and order events to Odoo (ADR-023).
    TaskSpec {
        id: "billing.odoo_flush",
        every_min: 15,
    },
    // Delete provider webhook ids and delivered Odoo events past their retention.
    TaskSpec {
        id: "billing.cleanup",
        every_min: 24 * 60,
    },
    // Ask the auth Worker to delete expired sessions, links, codes, tokens and challenges.
    TaskSpec {
        id: "identity.cleanup",
        every_min: 24 * 60,
    },
];

/// The task with this id.
pub fn find(id: &str) -> Option<&'static TaskSpec> {
    TASKS.iter().find(|t| t.id == id)
}

/// Whether a task that runs every `every_min` minutes is due on the tick at
/// `scheduled_ms`. Ticks are counted from the Unix epoch, so a 60-minute task
/// runs on the tick at the top of each hour and a daily task at 00:00 UTC.
pub fn due(every_min: i64, scheduled_ms: i64) -> bool {
    let tick = scheduled_ms.div_euclid(60_000).div_euclid(TICK_MIN);
    let every = (every_min / TICK_MIN).max(1);
    tick.rem_euclid(every) == 0
}

/// The tasks due on the tick at `scheduled_ms`, in run order.
pub fn due_at(scheduled_ms: i64) -> impl Iterator<Item = &'static TaskSpec> {
    TASKS.iter().filter(move |t| due(t.every_min, scheduled_ms))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIN: i64 = 60_000;

    #[test]
    fn task_list_is_well_formed() {
        for (i, t) in TASKS.iter().enumerate() {
            assert!(t.every_min > 0 && t.every_min % TICK_MIN == 0, "{}", t.id);
            let (domain, name) = t.id.split_once('.').expect("domain.name");
            assert!(!domain.is_empty() && !name.is_empty(), "{}", t.id);
            assert!(
                TASKS[..i].iter().all(|o| o.id != t.id),
                "duplicate {}",
                t.id
            );
        }
        assert_eq!(find("billing.periods").map(|t| t.every_min), Some(15));
        assert!(find("billing.nope").is_none());
    }

    #[test]
    fn every_tick_task_runs_on_every_tick() {
        for tick in 0..1_000 {
            assert!(due(15, tick * TICK_MIN * MIN));
        }
    }

    #[test]
    fn hourly_and_daily_tasks_run_once_per_period() {
        let day = 24 * 60 * MIN;
        let start = 20_000 * day;
        let ticks: Vec<i64> = (0..(2 * 24 * 4))
            .map(|i| start + i * TICK_MIN * MIN)
            .collect();
        let hourly = ticks.iter().filter(|&&t| due(60, t)).count();
        let daily: Vec<_> = ticks.iter().filter(|&&t| due(24 * 60, t)).collect();
        assert_eq!(hourly, 48);
        assert_eq!(daily, vec![&start, &(start + day)]);
    }

    #[test]
    fn late_firing_within_the_tick_still_counts() {
        // Cloudflare can fire a few seconds late; the tick is taken from the minute.
        let top_of_hour = 20_000 * 24 * 60 * MIN;
        assert!(due(60, top_of_hour + 42_000));
        assert!(!due(60, top_of_hour + TICK_MIN * MIN));
    }

    #[test]
    fn due_at_keeps_run_order() {
        let ids: Vec<_> = due_at(0).map(|t| t.id).collect();
        // The epoch is a daily tick too, so the daily tasks follow the 15-minute ones.
        assert_eq!(
            ids,
            vec![
                "billing.periods",
                "billing.odoo_flush",
                "billing.cleanup",
                "identity.cleanup"
            ]
        );
        let ids: Vec<_> = due_at(TICK_MIN * MIN).map(|t| t.id).collect();
        assert_eq!(ids, vec!["billing.periods", "billing.odoo_flush"]);
    }
}
