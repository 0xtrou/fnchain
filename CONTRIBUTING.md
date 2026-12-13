# Contributing to Fnchain

Fnchain is source-only, open-source software under the [MIT licence](LICENSE). There is no hosted service and no support promise, but issues and pull requests are welcome. By contributing you agree that your contribution is licensed under the MIT licence.

## Before you start

- Read [`CLAUDE.md`](CLAUDE.md): it holds the rules every contributor follows, human or agent (stack, functional APIs only, no private keys, catalog first, money as integer strings, golden vectors, error codes, short files).
- Check [`governance/decisions`](governance/decisions) for open questions and [`governance/adrs`](governance/adrs) for accepted decisions. Don't contradict an accepted ADR without proposing a new one.
- Security problems go through a private advisory, never a public issue: see [`SECURITY.md`](SECURITY.md).

## Set up

```bash
bun install                        # bun 1.4.4
rustup target add wasm32-unknown-unknown
bun scripts/dev.ts                 # the whole stack on your machine
```

[`docs/self-host.md`](docs/self-host.md) explains the stack, the deploy config and running it on your own Cloudflare account.

## Make a change

1. Branch from `main`. Keep a pull request to one API or one platform feature.
2. A new API starts in [`packages/catalog/apis.json`](packages/catalog/apis.json) and follows the [`add-api`](.claude/skills/add-api/SKILL.md) playbook: Rust types, logic, engine registration, golden vectors, docs.
3. Every error a client can see is declared with `errors!` in the crate that raises it. Codes are never renamed or reused.
4. Never hand-edit `packages/docs/generated/`; run `bun run docs:build`.
5. Commits follow Conventional Commits (`type(scope): subject`, at most 100 characters), checked by commitlint.
6. Run the release gate before you open the pull request:

   ```bash
   bun run gate
   ```

   It runs the line and comment checks, commitlint, the catalog, pricing and contracts checks, `cargo fmt`, `cargo clippy -D warnings`, every test and the generated docs check.

## What will not be merged

- Anything that accepts, generates, stores or logs private keys, seeds or mnemonics.
- Detection, labelling, risk scores or other data products: Fnchain is functional APIs only (input in, output out).
- Files of 1,000 lines or more, and unfinished code (TODO, FIXME, `todo!()`, "fix later").
- Production identities: real account ids, resource ids, keys, domains or personal contact details. Deployment settings belong in your own `deploy/local.json`.
