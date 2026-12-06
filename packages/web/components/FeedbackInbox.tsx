"use client";

import Link from "next/link";
import { useRouter } from "next/navigation";
import { useEffect } from "react";
import { feedbackHref } from "@/lib/feedback";
import type { FeedbackFilters } from "@/lib/feedback";
import type { TicketList, TicketThread } from "@/lib/api/types";
import { FeedbackIcon } from "./FeedbackIcon";
import { FeedbackList } from "./FeedbackList";
import { FeedbackThread } from "./FeedbackThread";

type Props = {
  filters: FeedbackFilters;
  now: string;
  list: TicketList | null;
  thread: TicketThread | null;
  /** Set when the list could not be loaded, or the open ticket could not. */
  error: string | null;
  threadError: string | null;
};

/** Phones show one column at a time. Wider screens open the newest ticket by themselves. */
const WIDE = "(min-width: 861px)";

function Head() {
  return (
    <div className="page-head">
      <div><h1>Feedback</h1><p>What your agents reported, and the answers from the Snapfzz team.</p></div>
    </div>
  );
}

export function FeedbackInbox({ filters, now, list, thread, error, threadError }: Props) {
  const router = useRouter();
  const first = list?.tickets[0]?.id;

  useEffect(() => {
    if (!filters.t && first && window.matchMedia(WIDE).matches) router.replace(feedbackHref({ ...filters, t: first }), { scroll: false });
  }, [filters, first, router]);

  if (error || !list) {
    return (
      <div className="fb-page" data-view="list">
        <Head />
        <section className="card fb-state" role="alert">
          <p>{error ?? "Feedback could not be loaded."}</p>
          <button type="button" className="btn sm" onClick={() => router.refresh()}>Retry</button>
        </section>
      </div>
    );
  }

  const unfiltered = !filters.status && !filters.kind && !filters.q;
  if (unfiltered && list.tickets.length === 0) {
    return (
      <div className="fb-page" data-view="list">
        <Head />
        <section className="fb-empty">
          <FeedbackIcon name="chat" size={20} />
          <p>No feedback yet. Agents send a report through the one-time link in the <span className="mono">X-Feedback-Url</span> header of every API response, and it shows up here.</p>
          <Link href="/docs" className="btn sm">Read the docs</Link>
        </section>
      </div>
    );
  }

  return (
    <div className="fb-page" data-view={filters.t ? "thread" : "list"}>
      <Head />
      <div className="card fb">
        <FeedbackList
          list={list}
          filters={filters}
          now={now}
          onSearch={(q) => router.replace(feedbackHref({ ...filters, q: q || undefined }), { scroll: false })}
        />
        {thread ? (
          <FeedbackThread key={thread.ticket.id} thread={thread} filters={filters} />
        ) : (
          <section className="fb-thread fb-blank" aria-label="Conversation">
            {threadError ? (
              <div role="alert" className="fb-state">
                <p>{threadError}</p>
                <button type="button" className="btn sm" onClick={() => router.refresh()}>Retry</button>
                <Link href={feedbackHref({ ...filters, t: undefined })} replace scroll={false} className="btn sm">Back to tickets</Link>
              </div>
            ) : (
              <p className="muted">Select a ticket to read the conversation.</p>
            )}
          </section>
        )}
      </div>
    </div>
  );
}
