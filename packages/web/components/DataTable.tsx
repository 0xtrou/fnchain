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
import { usePathname, useRouter, useSearchParams } from "next/navigation";
import { useMemo } from "react";

// Table rule (gumpbox-design): sticky header, first column frozen, every column sorts,
// search and filters, numbers right-aligned, row opens its detail page, sort, filter
// and page live in the URL. Pages of 25 rows.

export type ColumnMeta = { align?: "right"; filter?: { label: string; all: string }; width?: number };

type Props<T> = {
  data: T[];
  columns: ColumnDef<T, unknown>[];
  searchLabel: string;
  noun: string;
  pageSize?: number;
};

const SORT = "sort";
const PAGE = "page";
const QUERY = "q";

function readSort(v: string | null): SortingState {
  if (!v) return [];
  const [id, dir] = v.split(".");
  return id ? [{ id, desc: dir === "desc" }] : [];
}

export function DataTable<T>({ data, columns, searchLabel, noun, pageSize = 25 }: Props<T>) {
  const router = useRouter();
  const pathname = usePathname();
  const params = useSearchParams();

  const filterIds = columns.flatMap((c) => ((c.meta as ColumnMeta | undefined)?.filter && c.id ? [c.id] : []));
  const sorting = readSort(params.get(SORT));
  const globalFilter = params.get(QUERY) ?? "";
  const columnFilters: ColumnFiltersState = filterIds.flatMap((id) => {
    const v = params.get(id);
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
    router.replace(qs ? `${pathname}?${qs}` : pathname, { scroll: false });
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

  const options = useMemo(() => {
    const out: Record<string, string[]> = {};
    for (const id of filterIds) {
      out[id] = [...new Set(data.map((r) => String((r as Record<string, unknown>)[id] ?? "")))].sort((a, b) => a.localeCompare(b, undefined, { numeric: true }));
    }
    return out;
  }, [data, filterIds.join(",")]); // eslint-disable-line react-hooks/exhaustive-deps

  const total = table.getFilteredRowModel().rows.length;
  const rows = table.getRowModel().rows;
  const first = total === 0 ? 0 : pageIndex * pageSize + 1;
  const last = Math.min(total, (pageIndex + 1) * pageSize);
  const filtered = globalFilter !== "" || columnFilters.length > 0;

  return (
    <div className="dt">
      <div className="dt-tools">
        <input
          type="search"
          className="input dt-search"
          placeholder={searchLabel}
          aria-label={searchLabel}
          defaultValue={globalFilter}
          onChange={(e) => setParams({ [QUERY]: e.target.value })}
        />
        {table.getAllLeafColumns().flatMap((c) => {
          const f = (c.columnDef.meta as ColumnMeta | undefined)?.filter;
          if (!f) return [];
          return [
            <select key={c.id} className="input dt-filter" aria-label={f.label} value={params.get(c.id) ?? ""} onChange={(e) => setParams({ [c.id]: e.target.value })}>
              <option value="">{f.all}</option>
              {options[c.id]?.map((o) => <option key={o} value={o}>{o}</option>)}
            </select>,
          ];
        })}
      </div>
      <div className="dt-scroll">
        <table className="tbl dt-table">
          <thead>
            {table.getHeaderGroups().map((hg) => (
              <tr key={hg.id}>
                {hg.headers.map((h) => {
                  const meta = h.column.columnDef.meta as ColumnMeta | undefined;
                  const dir = h.column.getIsSorted();
                  return (
                    <th
                      key={h.id}
                      className={meta?.align === "right" ? "r" : undefined}
                      style={meta?.width ? { width: meta.width } : undefined}
                      aria-sort={dir === "asc" ? "ascending" : dir === "desc" ? "descending" : "none"}
                    >
                      <button type="button" className="dt-sort" onClick={h.column.getToggleSortingHandler()} title={`Sort by ${String(h.column.columnDef.header)}`}>
                        {flexRender(h.column.columnDef.header, h.getContext())}
                        <span className="dt-arrow" aria-hidden="true">{dir === "asc" ? "↑" : dir === "desc" ? "↓" : "↕"}</span>
                      </button>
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
                  No {noun} match.{" "}
                  {filtered && (
                    <button type="button" className="linkbtn" onClick={() => router.replace(pathname, { scroll: false })}>Clear filters</button>
                  )}
                </td>
              </tr>
            ) : (
              rows.map((r) => (
                <tr key={r.id} className="row-link">
                  {r.getVisibleCells().map((c) => {
                    const meta = c.column.columnDef.meta as ColumnMeta | undefined;
                    return <td key={c.id} className={meta?.align === "right" ? "r" : undefined}>{flexRender(c.column.columnDef.cell, c.getContext())}</td>;
                  })}
                </tr>
              ))
            )}
          </tbody>
        </table>
      </div>
      <div className="dt-foot">
        <span className="faint">{first}–{last} of {total}</span>
        <span className="dt-pages">
          <button type="button" className="theme-toggle" aria-label="Previous page" title="Previous page" disabled={!table.getCanPreviousPage()} onClick={() => table.previousPage()}>‹</button>
          <span className="faint">Page {table.getPageCount() === 0 ? 0 : pageIndex + 1} of {table.getPageCount()}</span>
          <button type="button" className="theme-toggle" aria-label="Next page" title="Next page" disabled={!table.getCanNextPage()} onClick={() => table.nextPage()}>›</button>
        </span>
      </div>
    </div>
  );
}
