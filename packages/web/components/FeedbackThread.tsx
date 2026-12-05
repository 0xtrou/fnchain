"use client";

import Link from "next/link";
import { useEffect, useRef, useState, useTransition } from "react";
import { markTicketRead, replyToTicket, setTicketStatus } from "@/app/app/actions";
import { AUTHOR_LABELS, KIND_LABELS, STATUS_LABELS, clockTime, feedbackHref, groupByDay } from "@/lib/feedback";
import type { FeedbackFilters } from "@/lib/feedback";
import type { TicketThread } from "@/lib/api/types";
import { FeedbackIcon } from "./FeedbackIcon";

const MAX = 4000;
const STATUS_BADGE = { open: "badge warn", answered: "badge ok", closed: "badge" } as const;

export function FeedbackThread({ thread, filters }: { thread: TicketThread; filters: FeedbackFilters }) {
  const { ticket, messages } = thread;
  const [text, setText] = useState("");
  const [pending, setPending] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, start] = useTransition();
  const scroller = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);

  // Opening a ticket with a new team reply marks it read.
  useEffect(() => {
    if (ticket.unread) void markTicketRead(ticket.id);
  }, [ticket.id, ticket.unread]);

  // The newest message is always in view.
  useEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [ticket.id, messages.length, pending]);

  // The box grows with the text, up to 160 px.
  useEffect(() => {
    const el = field.current;
    if (!el) return;
    el.style.height = "auto";
    el.style.height = `${Math.min(el.scrollHeight, 160)}px`;
  }, [text]);

  const send = () => {
    const body = text.trim();
    if (!body || busy) return;
    setError(null);
    setPending(body);
    setText("");
    start(async () => {
      const r = await replyToTicket(ticket.id, body);
      setPending(null);
      if (!r.ok) {
        setText(body);
        setError(r.message);
      } else field.current?.focus();
    });
  };

  const toggle = () => {
    setError(null);
    start(async () => {
      const r = await setTicketStatus(ticket.id, ticket.status === "closed" ? "open" : "closed");
      if (!r.ok) setError(r.message);
    });
  };

  const closed = ticket.status === "closed";
  const groups = groupByDay(messages);

  return (
    <section className="fb-thread" aria-label="Conversation">
      <header className="fb-head">
        <Link href={feedbackHref({ ...filters, t: undefined })} replace scroll={false} className="fb-ia fb-back" aria-label="Back to tickets" data-tip="Back to tickets">
          <FeedbackIcon name="back" />
        </Link>
        <div className="fb-head-main">
          <div className="fb-head-title">
            <span className="fb-kind">{KIND_LABELS[ticket.kind]}</span>
            <span className="mono fb-api">{ticket.api_id ?? "No API"}</span>
          </div>
          <div className="fb-head-sub faint">
            Request <Link href={`/app/logs/${encodeURIComponent(ticket.request_id)}`} className="mono fb-req">{ticket.request_id}</Link>
            {ticket.http_status ? ` · HTTP ${ticket.http_status}` : ""}
            {ticket.agent ? ` · ${ticket.agent}` : ""}
          </div>
        </div>
        <span className={STATUS_BADGE[ticket.status]}>{STATUS_LABELS[ticket.status]}</span>
        <button type="button" className="fb-ia" onClick={toggle} disabled={busy} aria-label={closed ? "Reopen ticket" : "Close ticket"} data-tip={closed ? "Reopen ticket" : "Close ticket"}>
          <FeedbackIcon name={closed ? "reopen" : "close"} />
        </button>
      </header>

      <div className="fb-msgs" ref={scroller} tabIndex={0} aria-label="Messages">
        {groups.map((g) => (
          <div key={g.key} className="fb-group">
            <div className="fb-day"><span>{g.label}</span></div>
            {g.items.map((m) => (
              <div key={m.id} className={m.author === "account" ? "fb-msg mine" : "fb-msg"}>
                {m.author !== "account" && <span className="fb-who">{AUTHOR_LABELS[m.author]}</span>}
                <div className="fb-bubble">
                  <p>{m.body}</p>
                  {m.expected && <p className="fb-exp"><span>Expected</span>{m.expected}</p>}
                </div>
                <time className="fb-clock faint" dateTime={m.created_at}>{clockTime(m.created_at)} UTC</time>
              </div>
            ))}
          </div>
        ))}
        {pending && (
          <div className="fb-group">
            <div className="fb-msg mine sending">
              <div className="fb-bubble"><p>{pending}</p></div>
              <span className="fb-clock faint">Sending</span>
            </div>
          </div>
        )}
      </div>

      <form className="fb-composer" onSubmit={(e) => { e.preventDefault(); send(); }}>
        {(closed || error || text.length > MAX - 500) && (
          <div className="fb-hint" role={error ? "alert" : undefined}>
            {error ? <span className="form-error">{error}</span> : closed ? <span className="faint">This ticket is closed. A reply opens it again.</span> : null}
            {text.length > MAX - 500 && <span className={text.length > MAX ? "form-error" : "faint"}>{text.length} / {MAX}</span>}
          </div>
        )}
        <div className="fb-compose-row">
          <textarea
            ref={field}
            className="fb-field"
            rows={1}
            value={text}
            placeholder="Write a reply"
            aria-label="Reply"
            onChange={(e) => setText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                send();
              }
            }}
          />
          <button type="submit" className="fb-ia fb-send" disabled={busy || text.trim() === "" || text.length > MAX} aria-label="Send reply" data-tip="Send reply">
            <FeedbackIcon name="send" />
          </button>
        </div>
      </form>
    </section>
  );
}
