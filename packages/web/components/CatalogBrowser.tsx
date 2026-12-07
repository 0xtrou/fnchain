"use client";

import type { ColumnDef } from "@tanstack/react-table";
import Link from "next/link";
import { DataTable } from "./DataTable";

export type CatalogRow = {
  id: string;
  endpoint: string;
  summary: string;
  chainLabel: string;
  groupLabel: string;
  tierLabel: string;
  status: "Live" | "Coming soon" | "CLI";
  /** Credits per call as a credit string ("0.001"); null when quoted or free. */
  credits: string | null;
  /** Runs in the CLI on the customer's machine, free. */
  free: boolean;
};

const columns: ColumnDef<CatalogRow, unknown>[] = [
  {
    id: "id",
    accessorKey: "id",
    header: "API",
    cell: (c) => (
      <>
        <Link href={`/docs/api/${c.row.original.id}`} className="mono row-target" style={{ fontWeight: 500 }}>{c.row.original.id}</Link>
        <div className="sub cat-sum">{c.row.original.summary}</div>
      </>
    ),
  },
  { id: "endpoint", accessorKey: "endpoint", header: "Route", cell: (c) => <span className="mono muted">{c.row.original.endpoint}</span> },
  { id: "chain", accessorKey: "chainLabel", header: "Chain", meta: { filter: { label: "Chain", all: "All chains" } } },
  { id: "group", accessorKey: "groupLabel", header: "Group", meta: { filter: { label: "Group", all: "All groups" } } },
  { id: "tier", accessorKey: "tierLabel", header: "Tier", meta: { filter: { label: "Tier", all: "All tiers" } } },
  {
    id: "status",
    accessorKey: "status",
    header: "Status",
    meta: { filter: { label: "Status", all: "All statuses" } },
    cell: (c) => <span className={c.row.original.status === "Coming soon" ? "badge" : "badge ok"}>{c.row.original.status}</span>,
  },
  {
    id: "credits",
    // Free CLI tools sort first, quoted jobs after every fixed price.
    accessorFn: (r) => (r.free ? -1 : r.credits === null ? Number.POSITIVE_INFINITY : Number(r.credits)),
    header: "Credits per call",
    meta: { align: "right" },
    cell: (c) => (c.row.original.free ? "Free (CLI)" : c.row.original.credits === null ? "Quoted" : c.row.original.credits),
  },
];

/** Every API in the catalog: search, filter by chain, group, tier and status, sort any column. */
export function CatalogBrowser({ rows }: { rows: CatalogRow[] }) {
  return (
    <div className="card" style={{ overflow: "hidden", paddingTop: 16 }}>
      <DataTable data={rows} columns={columns} searchLabel="Search by name, route or what it does" noun="APIs" rowLinks />
    </div>
  );
}
