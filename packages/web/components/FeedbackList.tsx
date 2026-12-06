"use client";

import Link from "next/link";
import { useEffect, useRef, useState } from "react";
import { KIND_LABELS, KIND_ORDER, STATUS_LABELS, STATUS_ORDER, feedbackHref, listTime } from "@/lib/feedback";
import type { FeedbackFilters } from "@/lib/feedback";
import type { Ticket, TicketList } from "@/lib/api/types";
import { FeedbackIcon } from "./FeedbackIcon";

type Props = {
  list: TicketList;
  filters: FeedbackFilters;
  now: string;
  /** Called with the new search text, after a short pause. */
  onSearch: (q: string) => void;
};

function Chip({ href, current, label, count }: { href: string; current: boolean; label: string; count?: number }) {
  return (
    <Link href={href} replace scroll={false} className="fb-chip" aria-current={current ? "true" : undefined}>
      {label}
      {count !== undefined && <span className="num">{count}</span>}
    </Link>
  );
}

function Row({ t, filters, now }: { t: Ticket; filters: FeedbackFilters; now: string }) {
  const selected = filters.t === t.id;
  return (
    <li>
      <Link
        href={feedbackHref({ ...filters, t: t.id })}
        scroll={false}
        className="fb-row"
        data-closed={t.status === "closed" ? "" : undefined}
        aria-current={selected ? "true" : undefined}
      >
        <span className="fb-row-top">
          <span className="fb-kind">{KIND_LABELS[t.kind]}</span>
          <span className="fb-api mono">{t.api_id ?? "No API"}</span>
          <time className="fb-time faint" dateTime={t.last_message_at} suppressHydrationWarning>{listTime(t.last_message_at, new Date(now))}</time>
        </span>
        <span className="fb-row-bottom">
          <span className={t.unread ? "fb-preview unread" : "fb-preview"}>
            {t.last_author === "account" && <span className="faint">You: </span>}
            {t.preview}
          </span>
          {t.unread && <span className="fb-dot" role="img" aria-label="Unread reply" />}
        </span>
      </Link>
    </li>
  );
}

export function FeedbackList({ list, filters, now, onSearch }: Props) {
  const [q, setQ] = useState(filters.q ?? "");
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
  useEffect(() => () => clearTimeout(timer.current), []);
  const statusTotal = STATUS_ORDER.reduce((n, s) => n + (list.counts.status[s] ?? 0), 0);
  const kindTotal = KIND_ORDER.reduce((n, k) => n + (list.counts.kind[k] ?? 0), 0);
  const filtered = !!(filters.status || filters.kind || filters.q);
  const base = { t: filters.t, q: filters.q };

  return (
    <section className="fb-list" aria-label="Tickets">
      <div className="fb-tools">
        <div className="fb-search">
          <FeedbackIcon name="search" />
          <input
            className="fb-search-input"
            type="search"
            value={q}
            maxLength={100}
            placeholder="Search tickets"
            aria-label="Search tickets"
            onChange={(e) => {
              const v = e.target.value;
              setQ(v);
              clearTimeout(timer.current);
              timer.current = setTimeout(() => onSearch(v.trim()), 300);
            }}
          />
        </div>
        <nav className="fb-chips" aria-label="Status">
          <Chip href={feedbackHref({ ...base, kind: filters.kind })} current={!filters.status} label="All" count={statusTotal} />
          {STATUS_ORDER.map((s) => (
            <Chip key={s} href={feedbackHref({ ...base, kind: filters.kind, status: s })} current={filters.status === s} label={STATUS_LABELS[s]} count={list.counts.status[s] ?? 0} />
          ))}
        </nav>
        <nav className="fb-chips" aria-label="Kind">
          <Chip href={feedbackHref({ ...base, status: filters.status })} current={!filters.kind} label="Any kind" count={kindTotal} />
          {KIND_ORDER.filter((k) => (list.counts.kind[k] ?? 0) > 0 || filters.kind === k).map((k) => (
            <Chip key={k} href={feedbackHref({ ...base, status: filters.status, kind: k })} current={filters.kind === k} label={KIND_LABELS[k]} count={list.counts.kind[k] ?? 0} />
          ))}
        </nav>
      </div>
      {list.tickets.length === 0 ? (
        <div className="fb-none">
          <p className="muted">No tickets match.</p>
          {filtered && <Link href={feedbackHref({ t: filters.t })} replace scroll={false} className="btn sm">Clear filters</Link>}
        </div>
      ) : (
        <ul className="fb-rows">
          {list.tickets.map((t) => <Row key={t.id} t={t} filters={filters} now={now} />)}
          {list.next_cursor && <li className="fb-more faint">Showing the latest {list.tickets.length}. Search to narrow the list.</li>}
        </ul>
      )}
    </section>
  );
}
