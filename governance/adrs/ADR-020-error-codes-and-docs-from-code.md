# ADR-020 · Error codes and every reference doc are generated from code

- Status: Accepted
- Date: 2026-12-05
- Amends: FR-GW-5 (error shape) and FR-DOC-1 (generated schemas) in the SRS.

## Context
The founder asked on 2026-12-05 ([DEC-021](../decisions/DEC-021-docs-generated-from-code.md)):
- every error message returns a code;
- a knowledge base explains each code;
- specs and docs are generated from code, versioned in code, and never out of date.

Hand-written reference docs drift. An agent that reads a stale error page or schema makes the wrong call, and that costs the customer money.

## Decision
1. **Error shape.** Every error has two keys:
   - `type`: the broad class, which sets the HTTP status;
   - `code`: the exact, stable reason.

   It also carries `message`, `field`, `fix`, `docs` (the knowledge-base URL), `retryable` and `request_id`, plus extras such as `pay_url`.
   - Platform codes are `snake_case` (`insufficient_credits`).
   - Domain codes are `<domain>.<name>` (`evm.invalid_hex`).
2. **Registry in code.**
   - Each crate declares its codes with the `errors!` macro (`gbx_shared_core::error`): code, type, title, description, fix, retryable, `since` version.
   - `ApiError` can only be built from a registered code.
   - The declaration is the documentation.
3. **Specs in code.**
   - Each domain core lists its live APIs as `ApiSpec`: id, summary, description, input and output schemas from the Rust types (`schemars`), domain error codes, and examples.
   - The examples are the golden vectors, so every documented example is a test.
   - A spec must name an API that exists in the catalog and must have vectors.
4. **Generator.** `packages/docs` (`gbx-docs`) writes `packages/docs/generated/`:
   - error knowledge base (`errors.json`, one page per code);
   - `openapi.json` (3.1), one page per live API, `llms.txt`;
   - pricing tables from `packages/pricing`.

   `bun run docs:build` regenerates the folder. `bun run docs:check` fails if any file differs. The release gate runs the check ([ADR-021](ADR-021-local-release-gate.md)).
5. **Versioning.**
   - The platform version is the workspace `Cargo.toml` version (`gbx_shared_core::VERSION`).
   - Every generated file states it, the OpenAPI `info.version` is it, and every error code records the version that introduced it.
   - Codes are never renamed or reused: a change is a new code.
6. **What stays hand-written.** Requirements (SRS), design docs, ADR, DEC and MEM records. They link to generated reference files instead of copying lists from them.

## Consequences
- The web docs site renders `packages/docs/generated/` (`@gumpbox-api/docs`). It does not keep its own copy.
- Adding an API or an error means changing code. The docs follow on the next `docs:build`, and the gate refuses a merge into main until they are committed.
- FR-GW-5's single `code` field becomes `type` + `code`. Clients branch on `code`.
