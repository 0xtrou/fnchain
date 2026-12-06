# ADR-036 · Snapfzz CLI: one npm package, a `console` scope and approvals on the website

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-005](ADR-005-stack-rust-backend-nextjs-frontend.md) (TypeScript run with bun), [ADR-006](ADR-006-non-custodial-no-private-keys.md) (no secrets in logs), [ADR-020](ADR-020-error-codes-and-docs-from-code.md) (errors and docs from code), [ADR-021](ADR-021-local-release-gate.md) (release gate), [ADR-027](ADR-027-api-engine-factory-builder.md) (factory builder)
- Supersedes in part: `agent-connect-oauth.md` §7 (credentials file, `snapfzz mcp install`)

## Context
On 2026-12-06 the founder asked for one npm package, `@snapfzz/cli`, with every function as a submodule of it, aligned with the platform as it is ("em tạo 1 cái @snapfzz/cli thôi nhé, tất cả các functionality đều là submodule của package này"). The founder added:
- secrets and sign-in use the operating system's credential store, checked on Linux, Windows and macOS;
- `auth` shows more information;
- the CLI manages every part of the console, and sensitive operations need consent: a request, approved on the website;
- the CLI stays separate: it does not proxy or touch other agents' runtimes or configs ("đừng động vào runtime của các agent khác nhé"); `snapfzz mcp list/request/remove` are fine;
- OAuth consent stays on the website, as before;
- commands follow the factory builder and the release cycle, with a conventional-commit guard;
- the information screens are a coloured TUI with the Snapfzz logo.

Until then the console routes accepted only a website session (`snapfzzs.`). OAuth tokens (`snapfzzo_`) worked only on the gateway and MCP. A public CLI cannot prove who it is, so any token it holds can be copied by anything else running as the person.

## Decision
1. **One package.** `packages/cli` publishes `@snapfzz/cli` with the `snapfzz` binary and subpath exports (`/auth`, `/console`, `/mcp`, `/tui`, `/builder`). TypeScript, built with bun to one Node-compatible file at release. No runtime dependencies.
2. **Built-in client.** Identity knows the client `snapfzz-cli` (name "Snapfzz CLI", any `http://127.0.0.1:<port>/callback`), never registered or fetched. Sign-in is the existing OAuth flow with PKCE and consent on the website, scopes `apis usage console`.
3. **`console` scope.** Only `snapfzz-cli` may ask for it (`identity.oauth_invalid_scope` otherwise). A token with it reads the console wherever a session can: identity, usage (`/internal/principal`), billing and feedback.
4. **Website only.** Approving requests, OAuth consent, adding passkeys and signing out refuse a CLI token (`identity.session_required`).
5. **Approvals.** A sensitive change from the CLI (keys create, roll, revoke; connection limit and disconnect; passkey removal; plan checkout, top-up, cancel) needs an approval. The CLI files `POST /v1/approvals {action, payload}`; identity stores the canonical change and its hash in D1 `approval`; the person approves on `/app/approvals/{id}`, signed in; the CLI repeats the call with `Snapfzz-Approval: <id>`. The owning Worker consumes the approval atomically: same account, same CLI connection, same action, same canonical payload, approved, not expired, not used. Pending requests last 10 minutes, approvals 10 minutes after approval, 20 pending per account.
6. **Secrets on the machine.** Tokens live in the OS credential store: macOS Keychain (`security`), Windows Credential Manager (`CredWriteW` through PowerShell), Linux Secret Service (`secret-tool`). Secrets go to those tools on stdin, never as arguments. No plain-text fallback: without a store, sign-in stops and says what to install.
7. **No agent runtimes.** `snapfzz mcp list|request|limit|remove` show and manage MCP connections through the console; `request` opens the website consent for a named agent. The CLI never writes another agent's config.
8. **Factory builder and release.** Each command is built with `command(id, "MAJOR.MINOR.PATCH")` and registered in one registry; help, completion and the generated reference come from it. `packages/cli/commands.lock.json` holds each command's flags; removing or changing one without a major version fails the check. The package version comes from conventional commits scoped `cli`; the release script runs only on `main`, after the gate, and publishes only when the founder asks.

## Consequences
- The console can be run from a terminal without a website session, and every sensitive change still needs the person, signed in on the website.
- A stolen CLI token reads account data but cannot create keys, spend money or disconnect apps without an approval.
- Billing depends on `snapfzz-identity-core` for the approval error codes it forwards.
- The web app gains `/app/approvals/[id]` and an Approvals list.
- `agent-connect-oauth.md` §7 is updated: package `@snapfzz/cli`, OS credential store, no `mcp install`.
