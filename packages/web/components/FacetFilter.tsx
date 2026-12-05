"use client";

import { useEffect, useId, useRef, useState } from "react";
import { PlusIcon } from "./LogsParts";

export type FacetOption = { value: string; label: string; count: number };

/** Closes on a click outside, on Escape and when focus leaves the popover. */
function usePopover() {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const down = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", down);
    document.addEventListener("keydown", key);
    return () => {
      document.removeEventListener("mousedown", down);
      document.removeEventListener("keydown", key);
    };
  }, [open]);
  return { open, setOpen, ref };
}

/** The dashed 32px button of a facet: its name, and what is chosen (up to two values, then "N selected"). */
function FacetButton({ label, summary, open, id, onClick }: { label: string; summary: string; open: boolean; id: string; onClick: () => void }) {
  return (
    <button type="button" className="lg-facet" aria-haspopup="dialog" aria-expanded={open} aria-controls={open ? id : undefined} onClick={onClick}>
      <PlusIcon />
      {label}
      {summary && (
        <>
          <i aria-hidden="true" />
          <b>{summary}</b>
        </>
      )}
    </button>
  );
}

/** A facet over fixed values: search (when there are many), options with counts, then "Clear filter". */
export function FacetFilter({ label, summary, options, selected, onChange, searchable }: {
  label: string;
  summary: string;
  options: FacetOption[];
  selected: string[];
  onChange: (next: string[]) => void;
  searchable?: boolean;
}) {
  const { open, setOpen, ref } = usePopover();
  const [find, setFind] = useState("");
  const id = useId();
  // The URL is the truth, but it answers after a round trip: show the click at once and follow the URL when it arrives.
  const [mine, setMine] = useState(selected);
  const [seen, setSeen] = useState(selected.join(","));
  if (seen !== selected.join(",")) {
    setSeen(selected.join(","));
    setMine(selected);
  }
  const shown = options.filter((o) => o.label.toLowerCase().includes(find.trim().toLowerCase()));
  const change = (next: string[]) => {
    setMine(next);
    onChange(next);
  };
  const toggle = (v: string) => change(mine.includes(v) ? mine.filter((x) => x !== v) : [...mine, v]);
  return (
    <div className="lg-facet-wrap" ref={ref}>
      <FacetButton label={label} summary={summary} open={open} id={id} onClick={() => setOpen(!open)} />
      {open && (
        <div className="lg-pop" id={id} role="dialog" aria-label={`Filter by ${label.toLowerCase()}`}>
          <p className="lg-pop-head">{label}</p>
          {searchable && <input className="lg-pop-search" type="search" placeholder={`Search ${label}`} aria-label={`Search ${label}`} value={find} onChange={(e) => setFind(e.target.value)} autoFocus />}
          <ul className="lg-pop-list">
            {shown.map((o) => (
              <li key={o.value}>
                <label className="lg-check">
                  <input type="checkbox" checked={mine.includes(o.value)} onChange={() => toggle(o.value)} />
                  <span title={o.label}>{o.label}</span>
                  <small>{o.count.toLocaleString("en-US")}</small>
                </label>
              </li>
            ))}
            {shown.length === 0 && <li className="lg-pop-none">No match.</li>}
          </ul>
          <button type="button" className="lg-pop-foot" disabled={mine.length === 0} onClick={() => change([])}>Clear filter</button>
        </div>
      )}
    </div>
  );
}

export type RangeChoice = { range: string | null; from: string | null; to: string | null };

/** The time range facet: presets, or two dates (UTC days, the end day included). */
export function RangeFilter({ summary, value, presets, onChange }: {
  summary: string;
  value: RangeChoice;
  presets: readonly { id: string; label: string }[];
  onChange: (next: RangeChoice) => void;
}) {
  const { open, setOpen, ref } = usePopover();
  const id = useId();
  const none: RangeChoice = { range: null, from: null, to: null };
  return (
    <div className="lg-facet-wrap" ref={ref}>
      <FacetButton label="Time range" summary={summary} open={open} id={id} onClick={() => setOpen(!open)} />
      {open && (
        <div className="lg-pop" id={id} role="dialog" aria-label="Filter by time range">
          <p className="lg-pop-head">Time range</p>
          <ul className="lg-pop-list">
            {presets.map((p) => (
              <li key={p.id}>
                <label className="lg-check">
                  <input type="radio" name={`${id}-range`} checked={value.range === p.id} onChange={() => onChange({ range: p.id, from: null, to: null })} />
                  <span>{p.label}</span>
                </label>
              </li>
            ))}
          </ul>
          <div className="lg-dates">
            <label>From<input type="date" value={value.from ?? ""} max={value.to ?? undefined} onChange={(e) => onChange({ range: null, from: e.target.value || null, to: value.to })} /></label>
            <label>To<input type="date" value={value.to ?? ""} min={value.from ?? undefined} onChange={(e) => onChange({ range: null, from: value.from, to: e.target.value || null })} /></label>
          </div>
          <button type="button" className="lg-pop-foot" disabled={!value.range && !value.from && !value.to} onClick={() => onChange(none)}>Clear filter</button>
        </div>
      )}
    </div>
  );
}
