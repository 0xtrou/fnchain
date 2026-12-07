"use client";

import { useEffect } from "react";
import { identify } from "@/lib/analytics/client";

/**
 * Ties analytics to the signed-in account (DEC-073): the internal account id, the plan id and the month
 * the account was created. Never the email or the name. Does nothing until the visitor accepts.
 * `planId` undefined: this page does not know the plan, so it is left as it is.
 */
export function AnalyticsIdentity({ accountId, planId, createdAt }: { accountId: string; planId?: string | null; createdAt: string }) {
  useEffect(() => {
    identify(accountId, { plan_id: planId, created_month: createdAt.slice(0, 7) });
  }, [accountId, planId, createdAt]);
  return null;
}
