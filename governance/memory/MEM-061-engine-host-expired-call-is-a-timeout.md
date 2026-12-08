# MEM-061 · The engine host answers a call that expired in the pool queue with a timeout (replaces MEM-060)

- Date: 2026-12-08.
- Source: `packages/host/containers/engine-host/src/pool.rs` (the change and its regression test), run on the dev host (54 cores, Rust 1.100.1).
- Replaces: MEM-060 (the diagnosis; its "not fixed" status no longer holds). Related: ADR-047, MEM-047.

## What changed
- The pool thread now tells the waiter what happened. It calls the work with `true` to run it and with `false` when it drops the work because the deadline passed in the queue; the work reports `Done(result)` or `Expired`. `Pool::run` answers `TimedOut` for `Expired` and for `Timeout`, and `Failed` only when the channel closes without a message, which is a panic.
- In every case where the deadline passed, the caller now gets 503 `upstream_unavailable` with a `call_not_answered` log line, never 500 `internal` ("the call panicked").

## Evidence
- Red, on the code before the change: the regression test `a_call_that_expired_in_the_queue_is_a_timeout_not_a_panic` failed with `left: 98, right: 0`. That is 98 calls without a panic reported as `Failed` in 800,000 calls, on 4 threads. `cargo test -p snapfzz-engine-host --lib pool::tests` exited 101.
- Green after the change: the same command exited 0 (3 tests). The panic case of `a_call_answers_or_times_out_and_the_pool_keeps_working` still answers `Failed`. `cargo test -p snapfzz-engine-host` passed (8, 10 and 7 tests) and clippy was clean.
- The gate test that failed at random is in `tests/signature.rs`. The file passed 28 of 30 runs before the change and 60 of 60 after it.

## Rule
- When more than one cause can close a channel, the waiter never infers the cause from the closed channel. The producer says which cause it was.
