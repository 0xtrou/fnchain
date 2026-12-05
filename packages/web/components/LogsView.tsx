"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect, useState, useTransition } from "react";
import { moreLogs } from "@/app/app/(shell)/logs/actions";
import type { LogFacet, LogList, LogRow } from "@/lib/api/types";
import { formatCredits } from "@/lib/credits";
import { activeFilters, DEFAULT_STATE, formatStamp, type LogState, rangeLabel, RANGES, statusTone, summarize, toSearch, valueLabel } from "@/lib/logs";
import { formatNumber } from "@/lib/pricing";
import { FacetFilter, type FacetOption, RangeFilter } from "./FacetFilter";
import { ArrowDown, ArrowUp, ColGroup, CloseIcon, CopyIcon, frozenClass, LOG_COLUMNS, LogRowsSkeleton, OpenIcon, SearchIcon, tableStyle } from "./LogsParts";

type Props = {
  state: LogState;
  /** The first page. `null` when it could not be loaded; `error` says why. */
  list: LogList | null;
  error: string | null;
  keyNames: Record<string, string>;
};

const EMPTY_FACET: LogFacet = [];

/** Options of a facet: what the counts say, plus chosen values that have no rows now. */
function options(facet: LogFacet, selected: string[], label: (v: string) => string): FacetOption[] {
  const rows = facet.map((f) => ({ value: f.value, label: label(f.value), count: f.count }));
  const missing = selected.filter((s) => !facet.some((f) => f.value === s)).map((value) => ({ value, label: label(value), count: 0 }));
  return [...rows, ...missing];
}

function CopyId({ id }: { id: string }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className="lg-act"
      data-tip={done ? "Copied" : "Copy request id"}
      aria-label="Copy request id"
      onClick={async (e) => {
        e.stopPropagation();
        try {
          await navigator.clipboard.writeText(id);
          setDone(true);
          setTimeout(() => setDone(false), 1500);
        } catch {
          // clipboard blocked: nothing to do
        }
      }}
    >
      <CopyIcon />
    </button>
  );
}

function Cells({ r, keyNames }: { r: LogRow; keyNames: Record<string, string> }) {
  return (
    <>
      <td className="fz-s mono"><Link href={`/app/logs/${r.request_id}`} className="lg-id" title={r.request_id}>{r.request_id}</Link></td>
      <td className="r">{formatStamp(r.ts)}</td>
      <td className="mono">{r.method}</td>
      <td className="mono" title={r.path}>{r.path || "-"}</td>
      <td className="mono" title={`${r.api_id} v${r.api_version}`}>{r.api_id}{r.api_version > 0 && <span className="faint"> v{r.api_version}</span>}</td>
      <td>
        <span className="lg-stat">
          <span className={`badge ${statusTone(r.status)}`}>{r.status}</span>
          {r.error_code && <span className="lg-code mono" title={r.error_code}>{r.error_code}</span>}
        </span>
      </td>
      <td className="r">{formatCredits(r.credits)}</td>
      <td className="r">{formatNumber(r.latency_ms)} ms</td>
      <td title={r.key_id}>{keyNames[r.key_id] ?? r.key_id}</td>
      <td>{valueLabel(r.channel)}</td>
      <td>{valueLabel(r.mode)}</td>
      <td className="fz-e">
        <span className="lg-acts">
          <Link href={`/app/logs/${r.request_id}`} className="lg-act" data-tip="Open request" aria-label="Open request" onClick={(e) => e.stopPropagation()}><OpenIcon /></Link>
          <CopyId id={r.request_id} />
        </span>
      </td>
    </>
  );
}

export function LogsView({ state, list, error, keyNames }: Props) {
  const router = useRouter();
  const [pending, start] = useTransition();
  const [typed, setTyped] = useState(state.q);
  const [pushedQ, setPushedQ] = useState(state.q);
  const [seenQ, setSeenQ] = useState(state.q);
  const [more, setMore] = useState<{ base: LogList; rows: LogRow[]; next: string | null } | null>(null);
  const [moreError, setMoreError] = useState<string | null>(null);
  const [loadingMore, setLoadingMore] = useState(false);

  // Back and forward change the URL without typing: show the URL's text.
  if (seenQ !== state.q) {
    setSeenQ(state.q);
    if (state.q !== pushedQ) setTyped(state.q);
  }

  const go = (next: LogState) => {
    setPushedQ(next.q);
    start(() => router.push(`/app/logs${toSearch(next) ? `?${toSearch(next)}` : ""}`, { scroll: false }));
  };

  useEffect(() => {
    if (typed === state.q) return;
    const t = setTimeout(() => go({ ...state, q: typed.trim() }), 400);
    return () => clearTimeout(t);
    // `go` only reads `state`, which is in the list.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [typed]);

  // Pages added by "Load more" belong to the first page they came after; a new first page drops them.
  const extra = list && more && more.base === list ? more : null;
  const rows = list ? [...list.rows, ...(extra?.rows ?? [])] : [];
  const next = list ? (extra ? extra.next : list.next_cursor) : null;
  const filters = activeFilters(state);
  const empty = list !== null && rows.length === 0;

  async function loadMore() {
    if (!list || !next || loadingMore) return;
    setLoadingMore(true);
    setMoreError(null);
    const r = await moreLogs(toSearch(state), next);
    setLoadingMore(false);
    if (r.ok) setMore({ base: list, rows: [...(extra?.rows ?? []), ...r.list.rows], next: r.list.next_cursor });
    else setMoreError(r.message);
  }

  const sortBy = (id: LogState["sort"]) => go({ ...state, sort: id, dir: state.sort === id && state.dir === "desc" ? "asc" : "desc" });
  const f = list?.facets;
  const keyLabel = (id: string) => keyNames[id] ?? id;

  return (
    <section className="lg-card" aria-label="Requests" aria-busy={pending}>
      <div className="lg-toolbar" role="search">
        <div className="lg-search">
          <SearchIcon />
          <input
            type="search"
            placeholder="Search request id or path"
            aria-label="Search request id or path"
            value={typed}
            onChange={(e) => setTyped(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter") go({ ...state, q: typed.trim() });
              if (e.key === "Escape") setTyped("");
            }}
          />
          {typed && <button type="button" className="lg-act lg-x" data-tip="Clear search" aria-label="Clear search" onClick={() => { setTyped(""); go({ ...state, q: "" }); }}><CloseIcon /></button>}
        </div>
        <div className="lg-facets">
          <FacetFilter label="API" searchable summary={summarize(state.api, (v) => v)} options={options(f?.api ?? EMPTY_FACET, state.api, (v) => v)} selected={state.api} onChange={(api) => go({ ...state, api })} />
          <FacetFilter label="Status" summary={summarize(state.status, (v) => v)} options={options(f?.status ?? EMPTY_FACET, state.status, (v) => v)} selected={state.status} onChange={(status) => go({ ...state, status })} />
          <FacetFilter label="Key" summary={summarize(state.key, keyLabel)} options={options(f?.key ?? EMPTY_FACET, state.key, keyLabel)} selected={state.key} onChange={(key) => go({ ...state, key })} />
          <FacetFilter label="Channel" summary={summarize(state.channel)} options={options(f?.channel ?? EMPTY_FACET, state.channel, valueLabel)} selected={state.channel} onChange={(channel) => go({ ...state, channel })} />
          <FacetFilter label="Mode" summary={summarize(state.mode)} options={options(f?.mode ?? EMPTY_FACET, state.mode, valueLabel)} selected={state.mode} onChange={(mode) => go({ ...state, mode })} />
          <RangeFilter summary={rangeLabel(state)} value={{ range: state.range, from: state.from, to: state.to }} presets={RANGES} onChange={(r) => go({ ...state, ...r })} />
          {filters > 0 && (
            <button type="button" className="lg-reset" onClick={() => { setTyped(""); go({ ...DEFAULT_STATE, sort: state.sort, dir: state.dir }); }}>
              <CloseIcon />Reset
            </button>
          )}
        </div>
        {list && <span className="lg-count" aria-live="polite">{formatNumber(rows.length)} of {formatNumber(list.total)} {list.total === 1 ? "request" : "requests"}</span>}
      </div>

      {error !== null ? (
        <div className="lg-empty" role="alert">
          <span>Could not load requests. {error}</span>
          <button type="button" className="btn sm" onClick={() => start(() => router.refresh())}>Retry</button>
        </div>
      ) : empty && !pending ? (
        <div className="lg-empty">
          <span>{filters > 0 ? "No requests match these filters." : "No requests yet. Calls made with an API key appear here about a minute later."}</span>
          {filters > 0 ? (
            <button type="button" className="btn sm" onClick={() => { setTyped(""); go({ ...DEFAULT_STATE, sort: state.sort, dir: state.dir }); }}>Reset filters</button>
          ) : (
            <Link href="/app/keys" className="btn sm">Create an API key</Link>
          )}
        </div>
      ) : (
        <div className="lg-wrap" tabIndex={0} role="region" aria-label="Requests table, scrolls sideways">
          <table className="lg-table" style={tableStyle}>
            <ColGroup />
            <thead>
              <tr>
                {LOG_COLUMNS.map((c) => (
                  <th key={c.id} className={`${c.right ? "r" : ""} ${frozenClass(c)}`.trim()} aria-sort={c.id === state.sort ? (state.dir === "asc" ? "ascending" : "descending") : undefined}>
                    {c.id === "actions" ? <span className="sr">{c.label}</span> : (
                      <button type="button" className="lg-sort" aria-pressed={c.id === state.sort} onClick={() => sortBy(c.id as LogState["sort"])}>
                        {c.label}
                        {c.id === state.sort && state.dir === "asc" ? <ArrowUp /> : <ArrowDown />}
                      </button>
                    )}
                  </th>
                ))}
              </tr>
            </thead>
            {pending || list === null ? (
              <LogRowsSkeleton rows={Math.min(Math.max(rows.length, 8), 12)} />
            ) : (
              <tbody>
                {rows.map((r) => (
                  <tr
                    key={r.request_id}
                    className="go"
                    onClick={(e) => {
                      if (!(e.target as HTMLElement).closest("a,button")) router.push(`/app/logs/${r.request_id}`);
                    }}
                  >
                    <Cells r={r} keyNames={keyNames} />
                  </tr>
                ))}
              </tbody>
            )}
          </table>
        </div>
      )}

      {list && !empty && error === null && (
        <div className="lg-foot">
          <span>
            {moreError ? <>Could not load more. {moreError}</> : next ? <>Showing {formatNumber(rows.length)} of {formatNumber(list.total)}</> : <>All {formatNumber(rows.length)} shown · kept {list.retention_days} days</>}
          </span>
          {(next || moreError) && <button type="button" className="btn sm" disabled={loadingMore} onClick={loadMore}>{loadingMore ? "Loading" : moreError ? "Retry" : "Load more"}</button>}
        </div>
      )}
    </section>
  );
}
