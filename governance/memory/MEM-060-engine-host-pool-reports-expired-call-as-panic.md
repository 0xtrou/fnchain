# MEM-060 · An engine-host call that expires in the pool queue can answer `internal` instead of `upstream_unavailable`

- Date: 2026-12-08.
- Source: `packages/host/containers/engine-host/src/pool.rs:43-48` and `:65-75`, `src/call.rs:84-104`; 30 runs of `cargo test -p snapfzz-engine-host --test signature` and 60 runs of its one test, on the dev host (54 cores, Rust 1.100.1).
- Related: ADR-047, MEM-047 (finding 4).

## What happened
- `bun run gate` failed in `a_call_past_its_time_limit_answers_upstream_unavailable` (`tests/signature.rs:188-192`) on a branch that changes Markdown files only: `(500, "internal")` instead of `(503, "upstream_unavailable")`. The test file failed in 2 of 30 runs. The test alone passed 60 of 60.
- The pool drops a call whose deadline passed while it waited in the queue (`pool.rs:43-48`). Dropping the work drops the result sender, so the channel closes. The request thread waits in `recv_timeout` until that same deadline (`pool.rs:71-72`). The two race. A timeout answers `Missed::TimedOut`: 503 `upstream_unavailable` and a `call_not_answered` log line. A closed channel answers `Missed::Failed`, which `call.rs:93` turns into `ApiError::internal("the call panicked")`: 500 and an `error_detail` log line. No panic happened.
- Shown without HTTP: `Pool::run(Instant::now(), || 7u8)` cannot panic, and reported `Failed` 21 to 30 times in each run of 200,000 calls (four parallel tests, each on `Pool::new(2, 8)`).

## Why it matters
- With the default 25 s limit (`src/limits.rs:31`) it needs every pool thread busy for 25 s and a queued call that expires just as a thread frees. That is rare, but when it happens the caller gets a 500 and the log names a panic that did not happen.
- It fails the gate at random: 2 of 30 runs of this test file on this host.

## Guard
- Not fixed. Proposed fix, not applied and not run: the pool thread tells the waiter that it dropped the work, so a dropped call is never told from a panicked one by a closed channel. `Work` takes a `run: bool`; the closure sends `Done(f())` when it runs and `Expired` when the pool thread drops it; `run` answers `TimedOut` for `Expired` and for `Timeout`, and `Failed` only when the channel closes without a message. Its regression test is the count above with `failed == 0`.
- Until the fix merges: a gate that fails only on this test, with `(500, "internal")`, is this race. Rerun `cargo test -p snapfzz-engine-host --test signature`, then the gate, and report every run. Any other failing test is a real failure.
