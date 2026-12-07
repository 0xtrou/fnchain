//! Jobs error codes (ADR-020).

snapfzz_shared_core::errors! {
    NOT_FOUND = "jobs.not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Job not found",
        description: "No job with this id belongs to the account of the key. A job of another account looks the same.",
        fix: "Use the `job_id` from the 202 answer of the call that started the job.";
    RESULT_NOT_READY = "jobs.result_not_ready", Conflict, retryable: true, since: "0.1.0",
        title: "The job has no result yet",
        description: "The job is queued or running, or it ended without a result (failed or cancelled).",
        fix: "Poll `GET /v1/jobs/{id}` until `status` is `succeeded`, then read the result.";
    RESULT_EXPIRED = "jobs.result_expired", Gone, retryable: false, since: "0.1.0",
        title: "The result was deleted",
        description: "Results are kept for 7 days after the job finished (FR-JOB-8).",
        fix: "Run the job again.";
    NOT_CANCELLABLE = "jobs.not_cancellable", Conflict, retryable: false, since: "0.1.0",
        title: "The job can no longer be cancelled",
        description: "Only a queued job can be cancelled. A running or finished job cannot.",
        fix: "Wait for the job to finish. A failed job costs no credits.";
    UPLOAD_NOT_FOUND = "jobs.upload_not_found", NotFound, retryable: false, since: "0.1.0",
        title: "Upload not found",
        description: "No upload with this id belongs to the account, or it expired (uploads are kept for 24 hours).",
        fix: "Upload the file again with `POST /v1/uploads` and use the new `upload_id`.";
    UPLOAD_TOO_LARGE = "jobs.upload_too_large", InvalidInput, retryable: false, since: "0.1.0", status: 413,
        title: "The upload is larger than 64 MB",
        description: "One upload holds at most 64 MB.",
        fix: "Split the list into several jobs.";
    UPLOAD_QUOTA = "jobs.upload_quota", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many uploaded bytes are waiting",
        description: "An account can hold at most 512 MB of uploads that have not expired. Uploads are kept for 24 hours and are free, so the total is capped.",
        fix: "Wait for older uploads to expire, or start the jobs that use them and upload the next files later.";
    UPLOAD_LENGTH_REQUIRED = "jobs.upload_length_required", InvalidInput, retryable: false, since: "0.1.0",
        title: "The upload has no Content-Length",
        description: "An upload must declare its size, so that it can be refused before it is read.",
        fix: "Send the file as the request body with a Content-Length header (curl --data-binary does).";
    INVALID_IDEMPOTENCY_KEY = "jobs.invalid_idempotency_key", InvalidInput, retryable: false, since: "0.1.0",
        title: "The Idempotency-Key is not valid",
        description: "The key must be 1 to 64 characters: letters, digits, `-`, `_` or `.`.",
        fix: "Send a shorter key made of those characters, for example a UUID.";
    IDEMPOTENCY_CONFLICT = "jobs.idempotency_conflict", Conflict, retryable: false, since: "0.1.0",
        title: "The Idempotency-Key was used for a different job",
        description: "The same key was sent with another API or another input. A key stands for one job.",
        fix: "Use a new key for a new job, or send the same input again to get the same job back.";
    TOO_MANY_ACTIVE = "jobs.too_many_active", RateLimited, retryable: true, since: "0.1.0",
        title: "Too many jobs are waiting or running",
        description: "An account can have at most 50 jobs queued or running at once.",
        fix: "Wait for some jobs to finish, then submit again. The call cost no credits.";
    ATTEMPTS_EXHAUSTED = "jobs.attempts_exhausted", JobFailed, retryable: true, since: "0.1.0",
        title: "The job did not finish after 3 attempts",
        description: "The job was interrupted three times (a node did not answer, or the Worker restarted). It cost no credits.",
        fix: "Run the job again.";
    HOLD_EXPIRED = "jobs.hold_expired", JobFailed, retryable: true, since: "0.1.0",
        title: "The job waited too long",
        description: "The job stayed in the queue longer than its credits could be held (2 hours), so they were released and the job did not run. It cost no credits.",
        fix: "Run the job again.";
    RUN_TIMEOUT = "jobs.run_timeout", JobFailed, retryable: false, since: "0.1.4",
        title: "The job ran too long",
        description: "A job may compute for at most 15 minutes. This one was stopped and cost no credits.",
        fix: "Split the input into smaller jobs.";
    QUEUE_UNAVAILABLE = "jobs.queue_unavailable", UpstreamUnavailable, retryable: true, since: "0.1.0",
        title: "The job could not be queued",
        description: "The queue did not accept the job. It was not charged.",
        fix: "Try again in a moment.";
}
