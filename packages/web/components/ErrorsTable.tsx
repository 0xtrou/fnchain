"use client";

import type { ColumnDef } from "@tanstack/react-table";
import Link from "next/link";
import { DataTable } from "@/components/DataTable";
import type { ErrorDoc } from "@/lib/errors-docs";

type Row = Pick<ErrorDoc, "code" | "title" | "type" | "status"> & { retry: "Yes" | "No" };

const columns: ColumnDef<Row, unknown>[] = [
  {
    id: "code",
    accessorKey: "code",
    header: "Code",
    cell: (c) => <Link href={`/docs/errors/${c.row.original.code}`} className="mono row-target" style={{ fontWeight: 500 }}>{c.row.original.code}</Link>,
  },
  { id: "title", accessorKey: "title", header: "Meaning", cell: (c) => <span className="muted">{c.row.original.title}</span> },
  { id: "type", accessorKey: "type", header: "Type", meta: { filter: { label: "Type", all: "All types" } }, cell: (c) => <span className="mono faint">{c.row.original.type}</span> },
  { id: "status", accessorKey: "status", header: "Status", meta: { align: "right", filter: { label: "Status", all: "All statuses" } }, filterFn: (row, id, v) => String(row.getValue(id)) === v },
  {
    id: "retry",
    accessorKey: "retry",
    header: "Retry",
    meta: { filter: { label: "Retry", all: "Retry: any" } },
    cell: (c) => (c.row.original.retry === "Yes" ? <span className="badge ok">Yes</span> : <span className="faint">No</span>),
  },
];

/** Every error code: sort, search, filter by type, status and retry, 25 per page. */
export function ErrorsTable({ rows }: { rows: Row[] }) {
  return <DataTable data={rows} columns={columns} searchLabel="Search error codes" noun="error codes" rowLinks />;
}
