# ADR-038 · CLI sign-in with a one-time code (OAuth device grant)

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-036](ADR-036-snapfzz-cli-console-scope-approvals.md) (the CLI, consent on the website)
- Supersedes in part: ADR-036 on how `snapfzz auth login` gets its tokens; the loopback redirect stays as `--loopback`

## Context
The founder asked for the CLI to sign in the way the GitHub CLI does ("cli login theo cơ chế device id như github cli oke đó em"). The redirect to `127.0.0.1` does not work over SSH, in containers, or when the browser is on another machine without pasting an address back.

## Decision
1. **Device authorization grant (RFC 8628)** for the built-in client `snapfzz-cli` only. Third-party apps keep the redirect flow, where the consent page shows where the answer goes.
   - `POST /oauth/device_authorization` (form `client_id`, `scope`) returns `device_code`, `user_code`, `verification_uri` (`{web}/device`), `verification_uri_complete`, `expires_in` (900) and `interval` (5).
   - `POST /oauth/token` with `grant_type=urn:ietf:params:oauth:grant-type:device_code` answers `authorization_pending`, `slow_down` (the interval grows by 5 s), `access_denied` or `expired_token`, then the usual token pair once. Each has a registered `identity.oauth_*` code.
   - The metadata document lists the endpoint and the grant type.
2. **The person's side is on the website, signed in.** `/device` asks for the code, shows the client, its scopes and a daily spend limit, and asks to check that the terminal shows the same code. `GET` and `POST /v1/oauth/device` need a website session. Allowing creates or updates the same grant as the redirect flow.
3. **Codes.**
   - The user code is `XXXX-XXXX` from 20 consonants (no vowels, no look-alikes). Case, spaces and dashes are ignored.
   - A signed-in account can enter at most 10 wrong codes in 10 minutes.
   - The device code is stored only as a hash. It lives 15 minutes and gives tokens once.
   - Expired rows are swept with the other identity tables.
4. **CLI.** `snapfzz auth login` (1.1.0) uses the code by default and opens `verification_uri_complete` when it can. `--no-browser` only prints it. `--loopback` keeps the redirect flow.

## Consequences
- Sign-in works over SSH and in containers, and nothing listens on the person's machine.
- A phishing page could ask someone to enter a code. The page names the CLI, shows the code to compare, and says to allow only a login you started. The device flow is limited to the first-party client.
- Migration `identity/0009_device_auth.sql` must be applied before the identity Worker is deployed.
