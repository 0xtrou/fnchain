"use server";

import { notFound, redirect } from "next/navigation";
import { getMock } from "@/lib/api/mock";
import { isMock } from "@/lib/env";
import { safeNext } from "@/lib/safe-next";

export async function payMockOrder(orderId: string, returnTo: string) {
  if (!isMock()) notFound();
  getMock().completeOrder(orderId);
  redirect(safeNext(returnTo, "/app/billing"));
}
