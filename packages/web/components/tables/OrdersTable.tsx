"use client";

import type { ColumnDef } from "@tanstack/react-table";
import { DataTable } from "@/components/DataTable";
import type { Order } from "@/lib/api/types";
import { formatCredits } from "@/lib/credits";
import { formatDay, formatUsd } from "@/lib/pricing";

const STATUS: Record<Order["status"], { label: string; cls: string }> = {
  paid: { label: "Paid", cls: "badge ok" },
  failed: { label: "Failed", cls: "badge bad" },
  pending: { label: "Pending", cls: "badge warn" },
};

function describe(o: Order): string {
  return o.kind === "topup" ? `Top-up · ${formatCredits(o.credits ?? 0)} credits` : `${(o.plan_id ?? "").toUpperCase()} · ${o.billing === "year" ? "yearly" : "monthly"}`;
}

const columns: ColumnDef<Order, unknown>[] = [
  { id: "created_at", accessorKey: "created_at", header: "Date", cell: (c) => formatDay(new Date(c.row.original.created_at), true) },
  { id: "description", accessorFn: describe, header: "Description" },
  { id: "kind", accessorFn: (o) => (o.kind === "topup" ? "Top-up" : "Plan"), header: "Type", meta: { filter: { label: "Type", all: "All types" } } },
  { id: "id", accessorKey: "id", header: "Order", cell: (c) => <span className="mono faint">{c.row.original.id}</span> },
  { id: "total_usd_cents", accessorKey: "total_usd_cents", header: "Amount", meta: { align: "right" }, cell: (c) => formatUsd(c.row.original.total_usd_cents) },
  {
    id: "status",
    accessorFn: (o) => STATUS[o.status].label,
    header: "Status",
    meta: { filter: { label: "Status", all: "All statuses" } },
    cell: (c) => <span className={STATUS[c.row.original.status].cls}>{STATUS[c.row.original.status].label}</span>,
  },
];

/** Orders from the merchant of record: sort, search, filter by type and status. */
export function OrdersTable({ orders }: { orders: Order[] }) {
  return <DataTable data={orders} columns={columns} searchLabel="Search orders" noun="orders" empty="No orders yet." urlKey="orders" />;
}
