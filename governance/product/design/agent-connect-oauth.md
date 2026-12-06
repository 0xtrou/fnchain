# Connecting agents: MCP clients and OAuth

- Status: Draft for implementation · 2026-12-05
- Implements: [ADR-012](../../adrs/ADR-012-agent-first-mcp-and-llm-search.md) (agents use the service; connecting must be one step)
- Client facts checked 2026-12-05. Clients change install links and callback URLs often: re-check before release.

## 1. What the user sees
One page, `/connect` (design: "Connect an agent" artboard on the UI canvas):
1. **Server URL** `https://mcp.snapfzz.com/mcp` with a Copy button.
2. **One click**: Add to Claude, Add to Grok Build (formerly Cursor), Add to VS Code, Add to Goose.
3. **One command** tabs: Claude Code, Codex, Gemini CLI, opencode, Droid, Amp, Cline, and `npx snapfzz mcp install` (detects installed agents and adds the server to each).
4. One line for other apps: paste the URL; sign-in opens on first use.
5. Collapsed: "No browser, or CI: use an API key" with the header form.

After sign-in the agent shows up in the dashboard under Agents with its own daily spend limit (set on the consent screen, default $5.00).

## 2. Clients, by priority

| # | Client | Add | Registration | Callback to allow |
|---|---|---|---|---|
| 1 | Claude Code | `claude mcp add --transport http snapfzz <url>` | CIMD, then DCR | loopback, any port |
| 2 | Claude (web, desktop, mobile) | `https://claude.ai/customize/connectors?modal=add-custom-connector&connectorName=Snapfzz&connectorUrl=<url-encoded>` | CIMD, then DCR | `https://claude.ai/api/mcp/auth_callback`, `https://claude.com/api/mcp/auth_callback` |
| 3 | Grok Build (formerly Cursor) | `cursor://anysphere.cursor-deeplink/mcp/install?name=snapfzz&config=<base64 {"url":…}>` | DCR | `https://www.cursor.com/agents/mcp/oauth/callback`, loopback |
| 4 | VS Code (Copilot) | `https://vscode.dev/redirect?url=<encoded vscode:mcp/install?{…}>` | CIMD, then DCR | `http://127.0.0.1:33418/`, `https://vscode.dev/redirect` |
| 5 | ChatGPT | paste URL in Plugins → Add custom MCP server (OAuth only, no API key option) | CIMD, then DCR | `https://chatgpt.com/connector_platform_oauth_redirect` (needs RFC 9207 `iss`), `https://chatgpt.com/connector/oauth/*` |
| 6 | Codex | `codex mcp add snapfzz --url <url>` then `codex mcp login snapfzz` | CIMD, then DCR | `http://127.0.0.1/callback`, any port |
| 7 | Gemini CLI | `gemini mcp add --transport http snapfzz <url>` then `/mcp auth snapfzz` | DCR | loopback `/oauth/callback` |
| 8 | Devin Desktop (formerly Windsurf) | paste URL in MCP settings | OAuth (details unverified) | — |
| — | Goose | `goose://extension?url=<enc>&type=streamable_http&id=snapfzz&name=Snapfzz` | CIMD, then DCR | loopback |
| — | opencode, Amp, Droid, Cline | CLI one-liners on `/connect` | CIMD/DCR | loopback (Amp manual client: `http://localhost:8976/oauth/callback`) |
| — | Zed, Kiro, Junie, Warp, Replit, Lovable, Bolt, v0 | paste URL | DCR or OAuth | per client |
| — | Roo Code, Continue, Augment | API key header (OAuth missing or unreliable) | — | — |

Full notes and sources: research report summarised in `governance/memory/` (2026-12-05).

## 3. Authorization server requirements
Needed to work with every client above:
1. **Protected resource metadata (RFC 9728).** Unauthenticated `/mcp` → `401` with `WWW-Authenticate: Bearer resource_metadata="https://mcp.snapfzz.com/.well-known/oauth-protected-resource"`. Serve the document at that path and at `/.well-known/oauth-protected-resource/mcp`. `resource` = `https://mcp.snapfzz.com/mcp` exactly; exactly one entry in `authorization_servers` (Claude uses only the first).
2. **AS metadata (RFC 8414)** at `https://auth.snapfzz.com/.well-known/oauth-authorization-server`: `code_challenge_methods_supported: ["S256"]`, `client_id_metadata_document_supported: true`, `token_endpoint_auth_methods_supported` includes `"none"`, `scopes_supported` includes `mcp` and `offline_access`, `registration_endpoint` present.
3. **Both CIMD and DCR.** CIMD: `client_id` is an HTTPS URL; fetch it (cache, size and time limits, SSRF guard per FR-GW-10) and trust its `redirect_uris`. DCR: accept public clients with https or loopback redirect URIs only.
4. **PKCE S256 required.** Accept RFC 8707 `resource`; tokens carry it as `aud`; `/mcp` rejects any other audience.
5. **`iss` in the authorization response (RFC 9207).**
6. **Token endpoint:** form-urlencoded; refresh tokens for public clients, rotated on use; `invalid_grant` for dead tokens; respond within 10 s (Claude's limit).
7. **Loopback redirects:** `http://localhost` and `http://127.0.0.1`, any port, any path.
8. **Consent screen** (web app, `/oauth/authorize`): signed-in person, account, client name and redirect host, access ("Call APIs, read usage"), **daily spend limit** field. Allow creates an `agent_grant`.

## 4. How it maps to our system
- An approved consent creates an **agent grant**: `agent_grant(id, account_id, client_id, client_name, created_by, daily_limit_credits, created_at, revoked_at)`. Access tokens are opaque random strings (hashed in KV like API keys, FR-GW-2) that resolve to `{account_id, agent_grant_id}`. Refresh tokens are stored hashed in D1.
- The gateway treats an agent grant like an API key with its own **daily limit**, enforced in the AccountDO (`reserve` checks the grant's spend today). The dashboard "Agents" list is the set of grants plus named API keys.
- `/mcp` accepts either an OAuth access token or `Authorization: Bearer snapfzz_live_…`. Keys in query strings are rejected.
- **Where the AS runs:** open question Q-11. Recommendation: a small Rust Worker `packages/identity/workers/auth` (the flows above are a few hundred lines; no library needed for CIMD/DCR/PKCE with `sha2` and `serde`). The consent page itself is a Next.js route that posts to it. Fallback if time is short: Cloudflare's `workers-oauth-provider` (TypeScript) as an exception to ADR-005.

## 5. API key fallback, per client
| Client | Header value from env |
|---|---|
| Claude Code, Amp, Droid, Kiro | `${SNAPFZZ_API_KEY}` |
| Grok Build / Cursor | `${env:SNAPFZZ_API_KEY}` |
| opencode | `{env:SNAPFZZ_API_KEY}` |
| VS Code | `${input:snapfzz-key}` with a password prompt |
| Codex | `bearer_token_env_var = "SNAPFZZ_API_KEY"` |

Claude Code does not fall back to OAuth when a header is set and the server answers 401: `npx snapfzz mcp install` writes either OAuth config or a header, never both.

## 6. Mount as a folder (mcpfs, ADR-034)
- OpenAI's mcpfs mounts the server read-only on Linux. It needs an API key (`MCPFS_BEARER_TOKEN`); it has no interactive OAuth.
- The site shows it on `/docs` ("Mount as a folder") and `/app/connections`, labelled "Developer preview", one copyable block per command (`packages/web/lib/mcpfs.ts`).
- A mount: `tools/` (the four tools as scripts), `resources/snapfzz/{catalog,pricing,errors,api/<api-id>}`, `skills/snapfzz/SKILL.md` and `references/REFERENCE.md` (also under `resources/skill/`), and `search`.
- Limits that shape the server: 5-second timeout per read or call, a 30-second cache, no writes. Known client issues are listed in ADR-034.

## 7. CLI (`npx @snapfzz/cli`, ADR-036)
- `packages/cli`, TypeScript (ADR-005), published to npm as `@snapfzz/cli` with the `snapfzz` binary. Calls the public HTTP and console APIs only; no business logic.
- Sign-in: `snapfzz auth login` runs the OAuth flow of §3 as the built-in client `snapfzz-cli` (PKCE, loopback redirect, consent on the website) with scopes `apis usage console`. Sensitive console changes need an approval on the website (console-api.md §3.2).
- Every command takes `--json`. Exit codes: 0 ok, 2 `invalid_input`, 3 `unauthorized`/`forbidden_*`, 4 `insufficient_credits` (prints `pay_url`), 5 `rate_limited`, 6 approval denied, expired or still waiting, 1 anything else.
- Tokens live in the OS credential store (macOS Keychain, Windows Credential Manager, Linux Secret Service), never in a file. `SNAPFZZ_API_KEY` works for `search`, `describe` and `call`.
- The CLI never writes another agent's config or touches its runtime. `snapfzz mcp list|request|limit|remove` manage MCP connections through the console; agents connect themselves (§2).
