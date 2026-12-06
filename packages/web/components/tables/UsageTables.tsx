"use client";

import type { ColumnDef } from "@tanstack/react-table";
import Link from "next/link";
import { DataTable } from "@/components/DataTable";
import { formatCredits } from "@/lib/credits";
import { formatDay, formatNumber, formatTimeUtc } from "@/lib/pricing";

// The usage page's tables (gumpbox-design table rule via DataTable). Rows come pre-joined from the server.

export type SpendRow = { id: string; label: string; calls: number; credits: number; share: number; docs: boolean; sub?: string };
export type DayRow = { date: string; calls: number; failed: number; credits: number };
export type CallRow = { request_id: string; ts: string; api_id: string; key: string; status: number; result: "OK" | "Error"; credits: number; latency_ms: number };

const meter = (share: number, credits: number) => (
  <div className="row" style={{ gap: 10, justifyContent: "flex-end" }}>
    <span className="meter"><span style={{ width: `${Math.round(share * 100)}%` }} /></span>
    <span className="num">{formatCredits(credits)}</span>
  </div>
);

const apiColumns: ColumnDef<SpendRow, unknown>[] = [
  { id: "label", accessorKey: "label", header: "API", cell: (c) => (c.row.original.docs ? <Link href={`/docs/api/${c.row.original.id}`} className="mono">{c.row.original.label}</Link> : <span className="mono">{c.row.original.label}</span>) },
  { id: "calls", accessorKey: "calls", header: "Calls", meta: { align: "right" }, cell: (c) => formatNumber(c.row.original.calls) },
  { id: "credits", accessorKey: "credits", header: "Credits", meta: { align: "right" }, cell: (c) => meter(c.row.original.share, c.row.original.credits) },
];

const keyColumns: ColumnDef<SpendRow, unknown>[] = [
  {
    id: "label",
    accessorKey: "label",
    header: "Key",
    cell: (c) => (
      <>
        <b style={{ fontWeight: 500 }}>{c.row.original.label}</b>
        {c.row.original.sub && <div className="sub mono">{c.row.original.sub}</div>}
      </>
    ),
  },
  { id: "calls", accessorKey: "calls", header: "Calls", meta: { align: "right" }, cell: (c) => formatNumber(c.row.original.calls) },
  { id: "credits", accessorKey: "credits", header: "Credits", meta: { align: "right" }, cell: (c) => meter(c.row.original.share, c.row.original.credits) },
];

const dayColumns: ColumnDef<DayRow, unknown>[] = [
  { id: "date", accessorKey: "date", header: "Date", cell: (c) => formatDay(new Date(c.row.original.date), true) },
  { id: "calls", accessorKey: "calls", header: "Calls", meta: { align: "right" }, cell: (c) => formatNumber(c.row.original.calls) },
  { id: "failed", accessorKey: "failed", header: "Failed", meta: { align: "right" }, cell: (c) => formatNumber(c.row.original.failed) },
  { id: "credits", accessorKey: "credits", header: "Credits", meta: { align: "right" }, cell: (c) => formatCredits(c.row.original.credits) },
];

const callColumns: ColumnDef<CallRow, unknown>[] = [
  {
    id: "ts",
    accessorKey: "ts",
    header: "Time",
    cell: (c) => (
      <Link href={`/app/logs/${c.row.original.request_id}`} className="row-target">
        {formatDay(new Date(c.row.original.ts))}, {formatTimeUtc(c.row.original.ts)}
      </Link>
    ),
  },
  { id: "api_id", accessorKey: "api_id", header: "API", meta: { filter: { label: "API", all: "All APIs" } }, cell: (c) => <span className="mono">{c.row.original.api_id}</span> },
  { id: "key", accessorKey: "key", header: "Key", meta: { filter: { label: "Key", all: "All keys" } } },
  {
    id: "result",
    accessorKey: "result",
    header: "Status",
    meta: { filter: { label: "Status", all: "All statuses" } },
    cell: (c) => <span className={c.row.original.result === "OK" ? "badge ok" : "badge bad"}>{c.row.original.status}</span>,
  },
  { id: "credits", accessorKey: "credits", header: "Credits", meta: { align: "right" }, cell: (c) => formatCredits(c.row.original.credits) },
  { id: "latency_ms", accessorKey: "latency_ms", header: "Latency", meta: { align: "right" }, cell: (c) => `${formatNumber(c.row.original.latency_ms)} ms` },
];

export function ByApiTable({ rows }: { rows: SpendRow[] }) {
  return <DataTable data={rows} columns={apiColumns} searchLabel="Search APIs" noun="APIs" empty="No calls in this range." urlKey="api" pageSize={10} />;
}

export function ByKeyTable({ rows }: { rows: SpendRow[] }) {
  return <DataTable data={rows} columns={keyColumns} searchLabel="Search keys" noun="keys" empty="No calls in this range." urlKey="key" pageSize={10} />;
}

export function ByDayTable({ rows }: { rows: DayRow[] }) {
  return <DataTable data={rows} columns={dayColumns} noun="days" empty="No calls in this range." urlKey="day" pageSize={14} />;
}

export function CallsTable({ rows }: { rows: CallRow[] }) {
  return <DataTable data={rows} columns={callColumns} searchLabel="Search calls" noun="calls" empty="No calls yet." urlKey="calls" rowLinks />;
}

/** Overview preview: the keys that used the most credits. The full table is on Usage. */
export function TopKeysTable({ rows }: { rows: SpendRow[] }) {
  return <DataTable data={rows} columns={keyColumns} noun="keys" empty="No calls yet." urlKey="top" pageSize={5} />;
}
