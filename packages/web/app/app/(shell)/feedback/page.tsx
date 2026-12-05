import type { Metadata } from "next";
import { FeedbackInbox } from "@/components/FeedbackInbox";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { TicketList, TicketThread } from "@/lib/api/types";
import { feedbackHref, isKind, isStatus } from "@/lib/feedback";

export const metadata: Metadata = { title: "Feedback" };

type Search = { status?: string; kind?: string; q?: string; t?: string };

/** The text to show for a failed call. A 401 is thrown again: withSession sends the person to sign in. */
function shown(e: unknown): string {
  if (isApiError(e) && e.unauthorized) throw e;
  return isApiError(e) ? e.message : "Something went wrong.";
}

export default async function FeedbackPage({ searchParams }: { searchParams: Promise<Search> }) {
  const sp = await searchParams;
  const filters = {
    status: isStatus(sp.status) ? sp.status : undefined,
    kind: isKind(sp.kind) ? sp.kind : undefined,
    q: sp.q?.trim().slice(0, 100) || undefined,
    t: sp.t?.slice(0, 80) || undefined,
  };
  const data = await withSession(async (api, token) => {
    let list: TicketList | null = null;
    let thread: TicketThread | null = null;
    let error: string | null = null;
    let threadError: string | null = null;
    try {
      list = await api.feedbackTickets(token, { status: filters.status, kind: filters.kind, q: filters.q, limit: 100 });
    } catch (e) {
      error = shown(e);
    }
    if (filters.t && list) {
      try {
        thread = await api.feedbackTicket(token, filters.t);
      } catch (e) {
        threadError = shown(e);
      }
    }
    return { list, thread, error, threadError };
  }, feedbackHref(filters));
  return <FeedbackInbox filters={filters} now={new Date().toISOString()} {...data} />;
}
