"use client";
import { useRef } from "react";
import type { ReactNode } from "react";

const Chevron = ({ d }: { d: string }) => (
  <svg width="16" height="16" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    <path d={d} />
  </svg>
);

/** A horizontal scroll-snap row with previous and next buttons. Swipe and keyboard scrolling work without them. */
export function Rail({ label, children }: { label: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  const move = (dir: 1 | -1): void => {
    const el = ref.current;
    if (!el) return;
    const reduce = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    el.scrollBy({ left: dir * el.clientWidth * 0.85, behavior: reduce ? "auto" : "smooth" });
  };
  return (
    <div className="rail-box">
      <div className="rail-nav">
        <button type="button" className="icon-btn" aria-label={`Scroll ${label} back`} onClick={() => move(-1)}><Chevron d="M10 3L5 8l5 5" /></button>
        <button type="button" className="icon-btn" aria-label={`Scroll ${label} forward`} onClick={() => move(1)}><Chevron d="M6 3l5 5-5 5" /></button>
      </div>
      <div className="rail" ref={ref} role="group" aria-label={label} tabIndex={0}>
        {children}
      </div>
    </div>
  );
}
