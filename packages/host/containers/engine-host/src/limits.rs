//! How much a request may send and how long it may take (MEM-047 finding 4, ADR-047). Caddy on
//! the VPS enforces the same numbers in front (`packages/host/README.md`); these hold when a
//! request reaches the host some other way, or Caddy's config drifts.
//!
//! - **Body size:** 1 MiB for a call (`MAX_BODY`), 2 MiB for a job plan, the 1 MiB head and
//!   64 MiB of uploads for a job run (`fnchain_jobs_core::flow::MAX_UPLOAD_BYTES`).
//! - **Slow clients:** every socket read and write waits at most `read_idle` / `write_idle`
//!   (`SO_RCVTIMEO`, `SO_SNDTIMEO` on the listening socket; Linux copies them to each accepted
//!   connection, see [`set_socket_timeouts`]), and a whole body must arrive within
//!   `call_body` or `job_body` ([`Deadline`]). A connection that stays silent is closed.
//! - **Work:** a call answers `upstream_unavailable` after `call_timeout` (the Worker gives up
//!   at 25 s, `fnchain_shared_edge::host::TIMEOUT_MS`); a job stream ends with `jobs.run_timeout`
//!   after `job_timeout` (a queue consumer runs at most 15 minutes, MEM-024).

use std::io::{self, Read};
use std::time::{Duration, Instant};

#[derive(Debug, Clone)]
pub struct Limits {
    pub call_body: Duration,
    pub job_body: Duration,
    pub call_timeout: Duration,
    pub job_timeout: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            call_body: Duration::from_secs(30),
            job_body: Duration::from_secs(120),
            call_timeout: Duration::from_millis(fnchain_shared_edge::host::TIMEOUT_MS),
            job_timeout: Duration::from_secs(15 * 60),
        }
    }
}

/// A body reader that fails once its deadline has passed. A read that blocks is not cut short:
/// the host sets no socket timeouts, and only signed requests reach a body read.
pub struct Deadline<'a> {
    inner: &'a mut dyn Read,
    until: Instant,
}

impl<'a> Deadline<'a> {
    pub fn new(inner: &'a mut dyn Read, limit: Duration) -> Self {
        Deadline {
            inner,
            until: Instant::now() + limit,
        }
    }
}

impl Read for Deadline<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if Instant::now() >= self.until {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "the request body took too long",
            ));
        }
        self.inner.read(buf)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_past_its_deadline_fails() {
        let mut src: &[u8] = b"abcdef";
        let mut r = Deadline::new(&mut src, Duration::from_secs(5));
        let mut buf = [0u8; 3];
        assert_eq!(r.read(&mut buf).unwrap(), 3);
        let mut src: &[u8] = b"abcdef";
        let mut late = Deadline::new(&mut src, Duration::ZERO);
        assert_eq!(
            late.read(&mut buf).unwrap_err().kind(),
            io::ErrorKind::TimedOut
        );
    }

    #[test]
    fn the_defaults_match_the_worker_and_the_queue() {
        let l = Limits::default();
        assert_eq!(l.call_timeout, Duration::from_secs(25));
        assert_eq!(l.job_timeout, Duration::from_secs(900));
        assert!(l.call_body < l.job_body);
    }
}
