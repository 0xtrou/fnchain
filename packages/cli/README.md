# @snapfzz/cli

The `snapfzz` command: find and call Snapfzz's functional crypto APIs, and manage keys, connected agents, usage, logs and billing from the terminal ([ADR-036](../../governance/adrs/ADR-036-snapfzz-cli-console-scope-approvals.md), [ADR-037](../../governance/adrs/ADR-037-cli-release-cycle.md)).

```bash
npm install -g @snapfzz/cli
snapfzz auth login
snapfzz search swap quote
snapfzz call evm.amm.quote --data '{"model":"constant_product","amount_in":"1000","reserve_in":"10000","reserve_out":"10000"}'
```

Every command, flag and exit code: [docs/reference.md](docs/reference.md) (generated from the code).

## How it works

- **Sign-in.** A one-time code, as `gh auth login` does it (OAuth device grant, RFC 8628, [ADR-038](../../governance/adrs/ADR-038-cli-device-sign-in.md)): the CLI shows `XXXX-XXXX`, you enter it at `snapfzz.com/device` signed in, and the CLI picks up the answer. Nothing listens on your machine, so it works over SSH. `--loopback` uses the redirect to `127.0.0.1` (OAuth with PKCE) instead. The tokens go to the system's credential store: macOS Keychain (`security`), Windows Credential Manager (advapi32 through PowerShell), Secret Service on Linux (`secret-tool`). The secret never appears on a command line. `SNAPFZZ_TOKEN` replaces the store in CI.
- **Changes need approval.** Creating, rolling or revoking keys, changing or removing connected apps, removing passkeys and payments file a request that the person approves on the website. The change then goes through once, exactly as asked. `--no-wait` and `--approval <id>` split this for scripts.
- **Streaming.** `logs list --all`, `logs tail` and `call --batch` print results as they arrive (NDJSON with `--json`). `call --raw` streams the response body.
- **Safe output.** Text from the server is stripped of terminal control characters before it is printed. Redirects are never followed, so a token only goes to the origin it is for.
- **Local tools.** `salt create2`, `salt create3` and `vanity` mine contract-address salts on your machine, on every CPU core, free and with no sign-in ([ADR-040](../../governance/adrs/ADR-040-salt-and-vanity-tools-run-locally.md), [ADR-041](../../governance/adrs/ADR-041-every-gpu-tool-in-the-cli-listed-as-free.md)). They take a deployer address and an init code hash, never a key; every salt is re-checked before it is printed. `--json` prints the result, `--max-attempts` and `--timeout` bound the search. `zk prove` says the local prover is not released yet.
- **Fast.** One bundled file with no runtime dependencies, about 80 KB, starting in about 50 ms under Node. One credential-store read per command. The public API list is cached on disk with ETag revalidation.

## Library

The package also exports its parts: `@snapfzz/cli` (`run`, `registry`, `Api`), `/auth` (credential stores, tokens, OAuth helpers), `/builder` (the command factory), `/approvals` and `/tui`.

## Development

```bash
bun run --filter @snapfzz/cli typecheck
bun run --filter @snapfzz/cli test          # unit and in-process command tests
bun run --filter @snapfzz/cli test:e2e      # against bun run dev:stack
bun packages/cli/scripts/lock.ts --check    # changed commands bumped their version
bun run docs:build                          # regenerates docs/reference.md too
```

Every command is built with `command(id, "MAJOR.MINOR.PATCH")` in `src/commands/` and registered in `src/registry.ts`. Commits that touch this package are scoped `cli` and touch nothing else. The CLI ships with the whole app under one version: the root `scripts/release.ts` writes it, tags `v<version>` and publishes the CLI (ADR-039).
