# MEM-031 · Table URL state without useSearchParams

- Date: 2026-12-06 (building `packages/web/components/DataTable.tsx`).
- In Next 16, `useSearchParams` in a statically rendered page makes everything below the nearest Suspense render only in the browser: `/catalog` lost its table from the server HTML. `router.replace` on a dynamic console page also re-runs the server component on every keystroke.
- Guard: tables read the query string with `useSyncExternalStore` (server snapshot `""`) and write it with `history.replaceState` plus a custom event. The server renders page 1 unsorted with full rows; the browser then applies the URL. Next keeps its router in sync with native history calls.
- Each table on a page sets `urlKey` so its parameters (`calls.sort`, `api.q`) do not collide.
- Related: ADR-019, gumpbox-design table rule (gumpbox-hq).
