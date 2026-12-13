# Error codes

<!-- Generated from code by fnchain-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

Every error has a broad `type`, which sets the HTTP status, and an exact `code`. Branch on `code`. Failed calls use no credits (FR-CR-2).

```json
{
  "error": {
    "code": "invalid_input",
    "docs": "/docs/errors/invalid_input",
    "field": "tx",
    "fix": "Fix the named field and send the request again. Failed calls cost no credits.",
    "message": "Field tx must be 0x-prefixed hex.",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```

| Code | Type | Status | Retry | Title |
|---|---|---|---|---|
| [`invalid_json`](invalid_json.md) | `invalid_input` | 400 | no | Request body is not valid JSON |
| [`invalid_input`](invalid_input.md) | `invalid_input` | 400 | no | Input is not valid |
| [`body_too_large`](body_too_large.md) | `invalid_input` | 413 | no | Request body is larger than 1 MB |
| [`missing_key`](missing_key.md) | `unauthorized` | 401 | no | No API key was sent |
| [`invalid_key`](invalid_key.md) | `unauthorized` | 401 | no | API key is not valid |
| [`invalid_session`](invalid_session.md) | `unauthorized` | 401 | no | Session is not valid |
| [`insufficient_credits`](insufficient_credits.md) | `insufficient_credits` | 402 | no | Not enough credits |
| [`forbidden_tier`](forbidden_tier.md) | `forbidden_tier` | 403 | no | This plan cannot use this tier |
| [`forbidden_benefit`](forbidden_benefit.md) | `forbidden_tier` | 403 | no | Benefit needs a higher plan |
| [`forbidden`](forbidden.md) | `forbidden` | 403 | no | Not allowed |
| [`forbidden_scope`](forbidden_scope.md) | `forbidden` | 403 | no | Connection lacks this scope |
| [`internal_only`](internal_only.md) | `forbidden` | 403 | no | Internal endpoint |
| [`route_not_found`](route_not_found.md) | `not_found` | 404 | no | No API at this path |
| [`api_not_available`](api_not_available.md) | `not_found` | 404 | no | API is listed but not live yet |
| [`local_tool`](local_tool.md) | `not_found` | 404 | no | This tool runs in the CLI |
| [`api_version_not_found`](api_version_not_found.md) | `not_found` | 404 | no | No such version of this API |
| [`api_version_sunset`](api_version_sunset.md) | `gone` | 410 | no | This version of the API has been retired |
| [`invalid_version`](invalid_version.md) | `invalid_input` | 400 | no | Version header is not valid |
| [`not_found`](not_found.md) | `not_found` | 404 | no | Resource not found |
| [`conflict`](conflict.md) | `conflict` | 409 | no | Conflicts with the current state |
| [`no_pulls_left`](no_pulls_left.md) | `conflict` | 409 | no | No draws left |
| [`no_subscription`](no_subscription.md) | `conflict` | 409 | no | No active plan |
| [`rate_limited`](rate_limited.md) | `rate_limited` | 429 | yes | Too many requests |
| [`upstream_unavailable`](upstream_unavailable.md) | `upstream_unavailable` | 503 | yes | A service we depend on is not answering |
| [`job_failed`](job_failed.md) | `job_failed` | 500 | yes | Job failed |
| [`internal`](internal.md) | `internal` | 500 | yes | Internal error |
| [`identity.magic_link_invalid`](identity.magic_link_invalid.md) | `unauthorized` | 401 | no | Sign-in link is not valid |
| [`identity.magic_link_other_browser`](identity.magic_link_other_browser.md) | `unauthorized` | 401 | no | Sign-in link opened in another browser |
| [`identity.too_many_keys`](identity.too_many_keys.md) | `conflict` | 409 | no | Too many API keys |
| [`identity.email_rate_limited`](identity.email_rate_limited.md) | `rate_limited` | 429 | yes | Too many sign-in emails |
| [`identity.invalid_token`](identity.invalid_token.md) | `unauthorized` | 401 | no | Access token is not valid |
| [`identity.oauth_invalid_request`](identity.oauth_invalid_request.md) | `invalid_input` | 400 | no | OAuth request is malformed |
| [`identity.oauth_invalid_client`](identity.oauth_invalid_client.md) | `unauthorized` | 401 | no | OAuth client is not known |
| [`identity.oauth_invalid_grant`](identity.oauth_invalid_grant.md) | `invalid_input` | 400 | no | Authorization code or refresh token is not valid |
| [`identity.oauth_unsupported_grant_type`](identity.oauth_unsupported_grant_type.md) | `invalid_input` | 400 | no | Grant type is not supported |
| [`identity.oauth_invalid_scope`](identity.oauth_invalid_scope.md) | `invalid_input` | 400 | no | Scope is not supported |
| [`identity.oauth_invalid_redirect_uri`](identity.oauth_invalid_redirect_uri.md) | `invalid_input` | 400 | no | Redirect URI is not allowed |
| [`identity.oauth_invalid_client_metadata`](identity.oauth_invalid_client_metadata.md) | `invalid_input` | 400 | no | Client metadata is not valid |
| [`identity.oauth_client_unreachable`](identity.oauth_client_unreachable.md) | `invalid_input` | 400 | yes | Client metadata document could not be fetched |
| [`identity.passkey_invalid`](identity.passkey_invalid.md) | `unauthorized` | 401 | no | Passkey sign-in failed |
| [`identity.passkey_registration_invalid`](identity.passkey_registration_invalid.md) | `invalid_input` | 400 | no | Passkey could not be added |
| [`identity.passkey_already_registered`](identity.passkey_already_registered.md) | `conflict` | 409 | no | Passkey is already registered |
| [`identity.too_many_passkeys`](identity.too_many_passkeys.md) | `conflict` | 409 | no | Too many passkeys |
| [`identity.passkey_not_found`](identity.passkey_not_found.md) | `not_found` | 404 | no | No such passkey |
| [`identity.approval_required`](identity.approval_required.md) | `forbidden` | 403 | no | Approval required |
| [`identity.approval_invalid`](identity.approval_invalid.md) | `forbidden` | 403 | no | Approval cannot be used |
| [`identity.approval_not_found`](identity.approval_not_found.md) | `not_found` | 404 | no | No such approval request |
| [`identity.approval_not_pending`](identity.approval_not_pending.md) | `conflict` | 409 | no | Approval request is already settled |
| [`identity.too_many_approvals`](identity.too_many_approvals.md) | `rate_limited` | 429 | yes | Too many pending approval requests |
| [`identity.oauth_authorization_pending`](identity.oauth_authorization_pending.md) | `invalid_input` | 400 | yes | Waiting for the person to enter the code |
| [`identity.oauth_slow_down`](identity.oauth_slow_down.md) | `invalid_input` | 400 | yes | Polling too fast |
| [`identity.oauth_access_denied`](identity.oauth_access_denied.md) | `invalid_input` | 400 | no | Sign-in was declined |
| [`identity.oauth_expired_token`](identity.oauth_expired_token.md) | `invalid_input` | 400 | no | Device code expired |
| [`identity.device_code_invalid`](identity.device_code_invalid.md) | `invalid_input` | 400 | no | That code is not valid |
| [`identity.session_required`](identity.session_required.md) | `forbidden` | 403 | no | Sign in on the website for this |
| [`identity.turnstile_failed`](identity.turnstile_failed.md) | `invalid_input` | 400 | no | Security check failed |
| [`identity.turnstile_unavailable`](identity.turnstile_unavailable.md) | `upstream_unavailable` | 503 | yes | Security check could not be verified |
| [`identity.disposable_email`](identity.disposable_email.md) | `forbidden` | 403 | no | No free test credits for a disposable email address |
| [`identity.same_mailbox`](identity.same_mailbox.md) | `forbidden` | 403 | no | Free test credits are used by another account |
| [`billing.unknown_plan`](billing.unknown_plan.md) | `invalid_input` | 400 | no | No such plan |
| [`billing.topup_out_of_range`](billing.topup_out_of_range.md) | `invalid_input` | 400 | no | Top-up amount is not allowed |
| [`billing.already_subscribed`](billing.already_subscribed.md) | `conflict` | 409 | no | Already on this plan |
| [`billing.checkout_unavailable`](billing.checkout_unavailable.md) | `upstream_unavailable` | 503 | yes | Checkout is not available |
| [`billing.disabled`](billing.disabled.md) | `forbidden` | 403 | no | Billing is off on this deployment |
| [`billing.daily_limit_reached`](billing.daily_limit_reached.md) | `rate_limited` | 429 | yes | Connection reached its daily limit |
| [`billing.webhook_signature_invalid`](billing.webhook_signature_invalid.md) | `unauthorized` | 401 | no | Webhook signature is not valid |
| [`billing.webhook_payload_invalid`](billing.webhook_payload_invalid.md) | `invalid_input` | 400 | no | Webhook payload is not understood |
| [`billing.pay_link_invalid`](billing.pay_link_invalid.md) | `not_found` | 404 | no | Payment link is not valid |
| [`billing.too_many_benefits`](billing.too_many_benefits.md) | `invalid_input` | 400 | no | More benefits than slots |
| [`billing.benefit_unavailable`](billing.benefit_unavailable.md) | `invalid_input` | 400 | no | Benefit cannot be picked yet |
| [`billing.benefit_change_used`](billing.benefit_change_used.md) | `conflict` | 409 | no | Benefits already changed this period |
| [`billing.admin_unauthorized`](billing.admin_unauthorized.md) | `unauthorized` | 401 | no | Admin token is not valid |
| [`billing.reservation_not_found`](billing.reservation_not_found.md) | `not_found` | 404 | no | Reservation not found |
| [`billing.invalid_grant`](billing.invalid_grant.md) | `invalid_input` | 400 | no | Grant is not valid |
| [`billing.dev_payments_off`](billing.dev_payments_off.md) | `not_found` | 404 | no | Dev payments are off |
| [`billing.order_not_payable`](billing.order_not_payable.md) | `conflict` | 409 | no | Order cannot be paid |
| [`billing.has_subscription`](billing.has_subscription.md) | `conflict` | 409 | no | Change the plan you have |
| [`billing.plan_change_failed`](billing.plan_change_failed.md) | `upstream_unavailable` | 503 | yes | Plan change did not go through |
| [`billing.no_scheduled_change`](billing.no_scheduled_change.md) | `not_found` | 404 | no | No plan change is scheduled |
| [`jackpot.cooldown`](jackpot.cooldown.md) | `rate_limited` | 429 | yes | Too soon for another spin |
| [`jackpot.daily_limit`](jackpot.daily_limit.md) | `rate_limited` | 429 | yes | No spins left today |
| [`jackpot.pot_empty`](jackpot.pot_empty.md) | `gone` | 410 | no | This jackpot pot is empty |
| [`jackpot.closed`](jackpot.closed.md) | `gone` | 410 | no | The jackpot is not running |
| [`jackpot.email_not_verified`](jackpot.email_not_verified.md) | `forbidden` | 403 | no | Verify your email to spin |
| [`jackpot.ip_limit`](jackpot.ip_limit.md) | `rate_limited` | 429 | yes | Too many spins from this network today |
| [`jackpot.wrong_channel`](jackpot.wrong_channel.md) | `forbidden` | 403 | no | Spin from the website or the Fnchain CLI |
| [`jackpot.disposable_email`](jackpot.disposable_email.md) | `forbidden` | 403 | no | No free spins for a disposable email address |
| [`jackpot.same_mailbox`](jackpot.same_mailbox.md) | `forbidden` | 403 | no | This mailbox already spins in another account |
| [`usage.invalid_range`](usage.invalid_range.md) | `invalid_input` | 400 | no | Usage range is not valid |
| [`usage.invalid_filter`](usage.invalid_filter.md) | `invalid_input` | 400 | no | Log filter is not valid |
| [`usage.invalid_cursor`](usage.invalid_cursor.md) | `invalid_input` | 400 | no | Log cursor is not valid |
| [`usage.log_not_found`](usage.log_not_found.md) | `not_found` | 404 | no | Request not found in the log |
| [`usage.log_expired`](usage.log_expired.md) | `gone` | 410 | no | Stored request and response are gone |
| [`usage.logs_export_not_included`](usage.logs_export_not_included.md) | `forbidden` | 403 | no | Logs export is not on the account |
| [`agents.unknown_resource`](agents.unknown_resource.md) | `not_found` | 404 | no | No such resource |
| [`agents.unknown_action`](agents.unknown_action.md) | `not_found` | 404 | no | No such action |
| [`agents.unknown_version`](agents.unknown_version.md) | `not_found` | 404 | no | No such version |
| [`agents.invalid_arguments`](agents.invalid_arguments.md) | `invalid_input` | 400 | no | Tool arguments are not valid |
| [`agents.unknown_uri`](agents.unknown_uri.md) | `not_found` | 404 | no | No resource at this URI |
| [`agents.invalid_cursor`](agents.invalid_cursor.md) | `invalid_input` | 400 | no | Pagination cursor is not valid |
| [`evm.invalid_hex`](evm.invalid_hex.md) | `invalid_input` | 400 | no | Input is not valid hex |
| [`evm.invalid_address`](evm.invalid_address.md) | `invalid_input` | 400 | no | Input is not a valid EVM address |
| [`evm.invalid_number`](evm.invalid_number.md) | `invalid_input` | 400 | no | Input is not a valid integer |
| [`evm.forbidden_secret`](evm.forbidden_secret.md) | `forbidden` | 403 | no | Input looks like a private key or recovery phrase |
| [`evm.invalid_abi`](evm.invalid_abi.md) | `invalid_input` | 400 | no | ABI or function signature is not valid |
| [`evm.abi_args_mismatch`](evm.abi_args_mismatch.md) | `invalid_input` | 400 | no | Arguments do not match the function |
| [`evm.calldata_decode_failed`](evm.calldata_decode_failed.md) | `invalid_input` | 400 | no | Calldata does not match the ABI |
| [`evm.tx_decode_failed`](evm.tx_decode_failed.md) | `invalid_input` | 400 | no | Raw transaction could not be decoded |
| [`evm.rlp_decode_failed`](evm.rlp_decode_failed.md) | `invalid_input` | 400 | no | Bytes are not valid RLP |
| [`evm.invalid_rlp_value`](evm.invalid_rlp_value.md) | `invalid_input` | 400 | no | Value cannot be RLP encoded |
| [`evm.invalid_signature`](evm.invalid_signature.md) | `invalid_input` | 400 | no | Signature is not valid |
| [`evm.invalid_typed_data`](evm.invalid_typed_data.md) | `invalid_input` | 400 | no | EIP-712 typed data is not valid |
| [`evm.invalid_pool_state`](evm.invalid_pool_state.md) | `invalid_input` | 400 | no | Pool state is not valid |
| [`evm.insufficient_liquidity`](evm.insufficient_liquidity.md) | `invalid_input` | 400 | no | Pool cannot fill this amount |
| [`evm.math_overflow`](evm.math_overflow.md) | `invalid_input` | 400 | no | Result does not fit in 256 bits |
| [`evm.invalid_hook_flags`](evm.invalid_hook_flags.md) | `invalid_input` | 400 | no | Hook permission flags are not valid |
| [`evm.salt_not_found`](evm.salt_not_found.md) | `invalid_input` | 400 | no | No salt found within the iteration limit |
| [`evm.too_many_authorizations`](evm.too_many_authorizations.md) | `invalid_input` | 400 | no | Transaction has too many EIP-7702 authorizations |
| [`evm.type_too_complex`](evm.type_too_complex.md) | `invalid_input` | 400 | no | ABI or typed-data type is nested too deeply or is too large |
| [`evm.invalid_position`](evm.invalid_position.md) | `invalid_input` | 400 | no | Position is not valid |
| [`evm.unsupported_network`](evm.unsupported_network.md) | `invalid_input` | 400 | no | Network is not supported by this API |
| [`evm.unsupported_proof_type`](evm.unsupported_proof_type.md) | `invalid_input` | 400 | no | Proof type is not supported |
| [`evm.bad_node_response`](evm.bad_node_response.md) | `upstream_unavailable` | 503 | yes | The node answered with something unexpected |
| [`evm.invalid_user_op`](evm.invalid_user_op.md) | `invalid_input` | 400 | no | UserOperation is not valid |
| [`evm.invalid_source`](evm.invalid_source.md) | `invalid_input` | 400 | no | Solidity source could not be read |
| [`evm.invalid_natspec`](evm.invalid_natspec.md) | `invalid_input` | 400 | no | NatSpec JSON is not valid |
| [`evm.invalid_bls_point`](evm.invalid_bls_point.md) | `invalid_input` | 400 | no | BLS key or signature is not a valid point |
| [`evm.vm_limit_exceeded`](evm.vm_limit_exceeded.md) | `invalid_input` | 400 | no | EVM call is over a limit |
| [`evm.vm_invalid_transaction`](evm.vm_invalid_transaction.md) | `invalid_input` | 400 | no | EVM call cannot start |
| [`evm.unsupported_compiler`](evm.unsupported_compiler.md) | `invalid_input` | 400 | no | Compiler version is not available |
| [`evm.compilation_failed`](evm.compilation_failed.md) | `invalid_input` | 400 | no | The compiler reported errors in the sources |
| [`evm.source.compile_timeout`](evm.source.compile_timeout.md) | `job_failed` | 500 | no | Compilation took too long |
| [`evm.source.compile_output_too_large`](evm.source.compile_output_too_large.md) | `job_failed` | 500 | no | Compiler output is too large |
| [`evm.contract_not_found`](evm.contract_not_found.md) | `invalid_input` | 400 | no | Contract is not in the compiler output |
| [`evm.no_code_at_address`](evm.no_code_at_address.md) | `invalid_input` | 400 | no | No contract code at this address |
| [`evm.bytecode_too_large`](evm.bytecode_too_large.md) | `invalid_input` | 400 | no | Bytecode is too large |
| [`evm.invalid_storage_layout`](evm.invalid_storage_layout.md) | `invalid_input` | 400 | no | Storage layout is not valid |
| [`evm.duplicate_recipient`](evm.duplicate_recipient.md) | `invalid_input` | 400 | no | A recipient appears more than once |
| [`evm.empty_input`](evm.empty_input.md) | `invalid_input` | 400 | no | The input has no rows |
| [`evm.too_many_rows`](evm.too_many_rows.md) | `invalid_input` | 400 | no | The input has more rows than one job accepts |
| [`evm.invalid_csv`](evm.invalid_csv.md) | `invalid_input` | 400 | no | The uploaded CSV is not valid |
| [`evm.invalid_series`](evm.invalid_series.md) | `invalid_input` | 400 | no | The price series is not valid |
| [`evm.invalid_range`](evm.invalid_range.md) | `invalid_input` | 400 | no | The price range is not valid |
| [`evm.invalid_event`](evm.invalid_event.md) | `invalid_input` | 400 | no | The event definition is not valid |
| [`evm.range_too_large`](evm.range_too_large.md) | `invalid_input` | 400 | no | The block range is too large for one job |
| [`evm.range_too_dense`](evm.range_too_dense.md) | `upstream_unavailable` | 503 | no | The node refuses even a one-block range |
| [`evm.work_too_large`](evm.work_too_large.md) | `invalid_input` | 400 | no | The job would simulate too much |
| [`evm.export_too_large`](evm.export_too_large.md) | `invalid_input` | 400 | no | The export has too many logs |
| [`util.invalid_candles`](util.invalid_candles.md) | `invalid_input` | 400 | no | Candles are not valid |
| [`util.invalid_decimal`](util.invalid_decimal.md) | `invalid_input` | 400 | no | Number is not a plain decimal |
| [`util.invalid_option`](util.invalid_option.md) | `invalid_input` | 400 | no | A render option is out of range |
| [`util.invalid_transfers`](util.invalid_transfers.md) | `invalid_input` | 400 | no | Transfers cannot be drawn |
| [`util.invalid_document`](util.invalid_document.md) | `invalid_input` | 400 | no | Document data is not valid |
| [`util.render_failed`](util.render_failed.md) | `internal` | 500 | no | Image could not be rendered |
| [`solana.invalid_mint`](solana.invalid_mint.md) | `invalid_input` | 400 | no | Mint address is not valid |
| [`solana.invalid_number`](solana.invalid_number.md) | `invalid_input` | 400 | no | Number is not a plain decimal |
| [`solana.invalid_option`](solana.invalid_option.md) | `invalid_input` | 400 | no | A render option is out of range |
| [`solana.mint_not_found`](solana.mint_not_found.md) | `not_found` | 404 | no | Mint account not found |
| [`solana.render_failed`](solana.render_failed.md) | `internal` | 500 | no | Image could not be rendered |
| [`feedback.invalid_token`](feedback.invalid_token.md) | `unauthorized` | 401 | no | Feedback link is not valid |
| [`feedback.expired`](feedback.expired.md) | `gone` | 410 | no | Feedback link expired |
| [`feedback.already_submitted`](feedback.already_submitted.md) | `conflict` | 409 | no | Feedback already sent for this request |
| [`feedback.secret_detected`](feedback.secret_detected.md) | `invalid_input` | 400 | no | Report contains something that looks like a secret |
| [`feedback.ticket_not_found`](feedback.ticket_not_found.md) | `not_found` | 404 | no | Feedback ticket not found |
| [`feedback.ticket_full`](feedback.ticket_full.md) | `conflict` | 409 | no | Ticket has too many messages |
| [`feedback.admin_unauthorized`](feedback.admin_unauthorized.md) | `unauthorized` | 401 | no | Admin token is not valid |
| [`jobs.not_found`](jobs.not_found.md) | `not_found` | 404 | no | Job not found |
| [`jobs.result_not_ready`](jobs.result_not_ready.md) | `conflict` | 409 | yes | The job has no result yet |
| [`jobs.result_expired`](jobs.result_expired.md) | `gone` | 410 | no | The result was deleted |
| [`jobs.not_cancellable`](jobs.not_cancellable.md) | `conflict` | 409 | no | The job can no longer be cancelled |
| [`jobs.upload_not_found`](jobs.upload_not_found.md) | `not_found` | 404 | no | Upload not found |
| [`jobs.upload_too_large`](jobs.upload_too_large.md) | `invalid_input` | 413 | no | The upload is larger than 64 MB |
| [`jobs.upload_quota`](jobs.upload_quota.md) | `rate_limited` | 429 | yes | Too many uploaded bytes are waiting |
| [`jobs.upload_length_required`](jobs.upload_length_required.md) | `invalid_input` | 400 | no | The upload has no Content-Length |
| [`jobs.invalid_idempotency_key`](jobs.invalid_idempotency_key.md) | `invalid_input` | 400 | no | The Idempotency-Key is not valid |
| [`jobs.idempotency_conflict`](jobs.idempotency_conflict.md) | `conflict` | 409 | no | The Idempotency-Key was used for a different job |
| [`jobs.too_many_active`](jobs.too_many_active.md) | `rate_limited` | 429 | yes | Too many jobs are waiting or running |
| [`jobs.attempts_exhausted`](jobs.attempts_exhausted.md) | `job_failed` | 500 | yes | The job did not finish after 3 attempts |
| [`jobs.hold_expired`](jobs.hold_expired.md) | `job_failed` | 500 | yes | The job waited too long |
| [`jobs.run_timeout`](jobs.run_timeout.md) | `job_failed` | 500 | no | The job ran too long |
| [`jobs.queue_unavailable`](jobs.queue_unavailable.md) | `upstream_unavailable` | 503 | yes | The job could not be queued |
| [`security.banned`](security.banned.md) | `forbidden` | 403 | no | Access blocked |
| [`security.refused`](security.refused.md) | `forbidden` | 403 | no | Request refused |
| [`security.too_many_requests`](security.too_many_requests.md) | `rate_limited` | 429 | yes | Too many requests from this address |
| [`security.admin_unauthorized`](security.admin_unauthorized.md) | `unauthorized` | 401 | no | Admin token is not valid |
| [`security.ban_not_found`](security.ban_not_found.md) | `not_found` | 404 | no | Ban not found |
