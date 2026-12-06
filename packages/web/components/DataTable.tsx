"use client";

import {
  type ColumnDef,
  type ColumnFiltersState,
  type SortingState,
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getPaginationRowModel,
  getSortedRowModel,
  useReactTable,
} from "@tanstack/react-table";
import { useMemo, useSyncExternalStore } from "react";

// Table rule (gumpbox-design): sticky header, first column frozen, every column sorts,
// search and filters, numbers right-aligned, row opens its detail page, sort, filter
// and page live in the URL. Pages of 25 rows.

export type ColumnMeta = { align?: "right"; filter?: { label: string; all: string }; width?: number; frozen?: "right"; label?: string };

type Props<T> = {
  data: T[];
  columns: ColumnDef<T, unknown>[];
  /** Placeholder of the search box; omit for tables too small to search. */
  searchLabel?: string;
  /** Plural noun for counts and the empty state: "error codes". */
  noun: string;
  /** Shown when there are no rows at all (not when filters hide them). */
  empty?: string;
  pageSize?: number;
  /** Prefix of this table's URL parameters, so several tables share a page. */
  urlKey?: string;
  /** The first cell holds a link with class row-target that opens the row's page. */
  rowLinks?: boolean;
};

// URL state through the History API: the server renders page 1 unsorted (full HTML for
// search engines), the browser then applies the URL, and typing never refetches the page.
const URL_EVENT = "datatable:url";
function subscribe(cb: () => void) {
  window.addEventListener("popstate", cb);
  window.addEventListener(URL_EVENT, cb);
  return () => {
    window.removeEventListener("popstate", cb);
    window.removeEventListener(URL_EVENT, cb);
  };
}
const useSearch = () => useSyncExternalStore(subscribe, () => window.location.search, () => "");

const equals = (row: { getValue: (id: string) => unknown }, id: string, v: unknown) => String(row.getValue(id)) === String(v);

function readSort(v: string | null): SortingState {
  if (!v) return [];
  const [id, dir] = v.split(".");
  return id ? [{ id, desc: dir === "desc" }] : [];
}

function cellClass(meta: ColumnMeta | undefined): string | undefined {
  const c = [meta?.align === "right" ? "r" : "", meta?.frozen === "right" ? "dt-frozen-r" : ""].filter(Boolean).join(" ");
  return c || undefined;
}

export function DataTable<T>({ data, columns: cols, searchLabel, noun, empty, pageSize = 25, urlKey, rowLinks = false }: Props<T>) {
  const key = (k: string) => (urlKey ? `${urlKey}.${k}` : k);
  const SORT = key("sort");
  const PAGE = key("page");
  const QUERY = key("q");
  const columns = useMemo(
    () => cols.map((c) => ((c.meta as ColumnMeta | undefined)?.filter && !c.filterFn ? { ...c, filterFn: equals } : c)),
    [cols],
  );
  const search = useSearch();
  const params = useMemo(() => new URLSearchParams(search), [search]);

  const filterIds = columns.flatMap((c) => ((c.meta as ColumnMeta | undefined)?.filter && c.id ? [c.id] : []));
  const param = (id: string) => params.get(key(id));
  const sorting = readSort(params.get(SORT));
  const globalFilter = params.get(QUERY) ?? "";
  const columnFilters: ColumnFiltersState = filterIds.flatMap((id) => {
    const v = param(id);
    return v ? [{ id, value: v }] : [];
  });
  const pageIndex = Math.max(0, Number(params.get(PAGE) ?? "1") - 1) || 0;

  function setParams(changes: Record<string, string | null>, resetPage = true) {
    const next = new URLSearchParams(params.toString());
    for (const [k, v] of Object.entries(changes)) {
      if (v === null || v === "") next.delete(k);
      else next.set(k, v);
    }
    if (resetPage) next.delete(PAGE);
    const qs = next.toString();
    window.history.replaceState(window.history.state, "", `${window.location.pathname}${qs ? `?${qs}` : ""}${window.location.hash}`);
    window.dispatchEvent(new Event(URL_EVENT));
  }

  const table = useReactTable({
    data,
    columns,
    state: { sorting, globalFilter, columnFilters, pagination: { pageIndex, pageSize } },
    onSortingChange: (u) => {
      const s = typeof u === "function" ? u(sorting) : u;
      setParams({ [SORT]: s[0] ? `${s[0].id}.${s[0].desc ? "desc" : "asc"}` : null });
    },
    onPaginationChange: (u) => {
      const p = typeof u === "function" ? u({ pageIndex, pageSize }) : u;
      setParams({ [PAGE]: p.pageIndex > 0 ? String(p.pageIndex + 1) : null }, false);
    },
    globalFilterFn: "includesString",
    getCoreRowModel: getCoreRowModel(),
    getSortedRowModel: getSortedRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getPaginationRowModel: getPaginationRowModel(),
    autoResetPageIndex: false,
  });

  const coreRows = table.getCoreRowModel().rows;
  const options = useMemo(() => {
    const out: Record<string, string[]> = {};
    for (const id of filterIds) {
      out[id] = [...new Set(coreRows.map((r) => String(r.getValue(id) ?? "")))].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
    }
    return out;
  }, [coreRows, filterIds.join(",")]); // eslint-disable-line react-hooks/exhaustive-deps

  const total = table.getFilteredRowModel().rows.length;
  const rows = table.getRowModel().rows;
  const first = total === 0 ? 0 : pageIndex * pageSize + 1;
  const last = Math.min(total, (pageIndex + 1) * pageSize);
  const filtered = globalFilter !== "" || columnFilters.length > 0;

  return (
    <div className="dt">
      {(searchLabel || filterIds.length > 0) && (
      <div className="dt-tools">
        {searchLabel && (
          <input
            type="search"
            className="input dt-search"
            placeholder={searchLabel}
            aria-label={searchLabel}
            value={globalFilter}
            onChange={(e) => setParams({ [QUERY]: e.target.value })}
          />
        )}
        {table.getAllLeafColumns().flatMap((c) => {
          const f = (c.columnDef.meta as ColumnMeta | undefined)?.filter;
          if (!f) return [];
          return [
            <select key={c.id} className="input dt-filter" aria-label={f.label} value={param(c.id) ?? ""} onChange={(e) => setParams({ [key(c.id)]: e.target.value })}>
              <option value="">{f.all}</option>
              {options[c.id]?.map((o) => <option key={o} value={o}>{o}</option>)}
            </select>,
          ];
        })}
      </div>
      )}
      <div className="dt-scroll">
        <table className="tbl dt-table">
          <thead>
            {table.getHeaderGroups().map((hg) => (
              <tr key={hg.id}>
                {hg.headers.map((h) => {
                  const meta = h.column.columnDef.meta as ColumnMeta | undefined;
                  const dir = h.column.getIsSorted();
                  const label = meta?.label ?? (typeof h.column.columnDef.header === "string" ? h.column.columnDef.header : h.column.id);
                  return (
                    <th
                      key={h.id}
                      className={cellClass(meta)}
                      style={meta?.width ? { width: meta.width } : undefined}
                      aria-sort={h.column.getCanSort() ? (dir === "asc" ? "ascending" : dir === "desc" ? "descending" : "none") : undefined}
                    >
                      {h.column.getCanSort() ? (
                        <button type="button" className="dt-sort" onClick={h.column.getToggleSortingHandler()} title={`Sort by ${label}`}>
                          {flexRender(h.column.columnDef.header, h.getContext())}
                          <span className="dt-arrow" aria-hidden="true">{dir === "asc" ? "↑" : dir === "desc" ? "↓" : "↕"}</span>
                        </button>
                      ) : (
                        flexRender(h.column.columnDef.header, h.getContext())
                      )}
                    </th>
                  );
                })}
              </tr>
            ))}
          </thead>
          <tbody>
            {rows.length === 0 ? (
              <tr>
                <td colSpan={columns.length} className="dt-empty">
                  {!filtered && empty ? empty : `No ${noun} match.`}{" "}
                  {filtered && (
                    <button type="button" className="linkbtn" onClick={() => setParams(Object.fromEntries([QUERY, ...filterIds.map(key)].map((k) => [k, null])))}>Clear filters</button>
                  )}
                </td>
              </tr>
            ) : (
              rows.map((r) => (
                <tr key={r.id} className={rowLinks ? "row-link" : undefined}>
                  {r.getVisibleCells().map((c) => {
                    const meta = c.column.columnDef.meta as ColumnMeta | undefined;
                    return <td key={c.id} className={cellClass(meta)}>{flexRender(c.column.columnDef.cell, c.getContext())}</td>;
                  })}
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
      <div className="dt-foot">
        <span className="faint">{first}–{last} of {total} {noun}</span>
        {table.getPageCount() > 1 && (
        <span className="dt-pages">
          <button type="button" className="theme-toggle" aria-label="Previous page" title="Previous page" disabled={!table.getCanPreviousPage()} onClick={() => table.previousPage()}>‹</button>
          <span className="faint">Page {table.getPageCount() === 0 ? 0 : pageIndex + 1} of {table.getPageCount()}</span>
          <button type="button" className="theme-toggle" aria-label="Next page" title="Next page" disabled={!table.getCanNextPage()} onClick={() => table.nextPage()}>›</button>
        </span>
        )}
      </div>
    </div>
  );
}
