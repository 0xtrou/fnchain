# ADR-025 · Each major version of an API is a product

- Status: Accepted
- Date: 2026-12-05

## Context
On 2026-12-05 the founder decided on the following ([DEC-027](../decisions/DEC-027-api-versions-as-products.md)):
- Every API has versions, and they work like products: each has its own price, its own docs and its own support dates.
- At most three versions of one API run at the same time.
- A version means a major version: 1.0.0, 2.0.0, 3.0.0.
- Minor and patch releases still ship as normal inside a major, as long as they are backward compatible.

## Decision
1. **Product = API id + major version**, for example `evm.tx.decode@1`. Each major has:
   - its own price: a `credit_tier` per version in the catalog, so the credits still come from `packages/pricing` (ADR-010);
   - its own docs page;
   - its own lifecycle.
2. **The catalog lists the versions.** In `apis.json`, an API with code has `versions`:
   ```json
   "versions": [{ "major": 1, "status": "stable", "credit_tier": "instant",
                  "released_at": "2026-12-05", "deprecated_at": null, "sunset_at": null }]
   ```
   - `status` is one of `beta`, `stable`, `deprecated` or `sunset`.
   - Catalog first: a major exists in the catalog before its code.
   - The API's top-level `credit_tier` is the plan for versions not yet listed.
3. **At most three live majors per API.** A major is live when it is not `sunset`. `catalog:check` enforces the limit and the following rules:
   - `deprecated` needs `deprecated_at`;
   - `sunset` needs `sunset_at`;
   - `sunset_at` is at least 90 days after `deprecated_at`.
4. **Code declares the full semver.** Each major is its own `Api::builder(id, "1.4.2")` in the domain engine ([ADR-027](ADR-027-api-engine-factory-builder.md)); its major must match a catalog entry.
   - Minor and patch releases change in code only.
   - `packages/docs/versions.lock.json` keeps the last released input and output schema of every stable or deprecated major. `docs:check` (in the release gate) fails when:
     - a schema changed and the minor was not bumped;
     - the change is not backward compatible: an input property removed or retyped, a new required input property, or an output property removed or retyped. Release a new major instead.
   - `beta` majors may change freely.
5. **Calling a version.**
   - Default: the highest `stable` major, or the highest `beta` major if none is stable.
   - Pin with the header `Gumpbox-Version: 2` (or `2.0.0`), or with `version` in MCP `invoke_resource_action`.
   - Every response carries `X-Api-Version: evm.tx.decode@1.4.2`.
   - A `deprecated` major also sends `Deprecation` and `Sunset` headers.
   - A sunset or unknown major fails with `api_version_sunset` (410) or `api_version_not_found` (404). Neither costs credits.
6. **Billing and usage.** Raw events carry `api_version` (the major). Usage, invoices and the dashboard can split by version, and each major is priced by its own tier.
7. **The platform path stays `/v1`.** It changes only if the whole platform contract breaks.

## Consequences
- An API can move to a better contract without breaking agents pinned to the old one, and the old one can be priced and retired on its own dates.
- Three live majors bound the code kept alive per API.
- Docs list every live major with its price, status and dates, generated from the catalog and the code.
