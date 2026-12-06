# MEM-034 · Forwarded error codes must be in the caller's registry

- Date: 2026-12-06 (found in the CLI approvals e2e).
- What happened: billing called identity's `/internal/approvals/consume`, which answered `identity.approval_required`. Billing's `remote_error` turns a code it does not know into `upstream_unavailable` (503). The CLI then saw a retryable outage instead of "approval needed".
- Fix: billing depends on `snapfzz-identity-core` and maps the approval codes it forwards in `push::approved`.
- Guard: a Worker that passes on another domain's error code must have that code in its registry, through the owning core crate. Test the forwarded code end to end, not only the happy path.
- Related: ADR-020, ADR-036.
