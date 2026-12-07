"use client";

import { useState } from "react";
import { track } from "@/lib/analytics/client";
import { copyEventFor, type CopyEvent } from "@/lib/analytics/events";

/**
 * `label` can be an icon; then pass `ariaLabel` so the button has a name.
 * `event`: the analytics event a copy sends (never the text). Left out, the page decides (events.ts); null sends none.
 */
export function CopyButton({ text, label = "Copy", ariaLabel, className = "btn sm", style, event }: { text: string; label?: React.ReactNode; ariaLabel?: string; className?: string; style?: React.CSSProperties; event?: CopyEvent | null }) {
  const [done, setDone] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setDone(true);
      const e = event === undefined ? copyEventFor(window.location.pathname) : event;
      if (e) track(e);
      setTimeout(() => setDone(false), 1600);
    } catch {
      // clipboard blocked: nothing to do
    }
  }
  return (
    <button type="button" className={className} style={style} onClick={copy} aria-label={ariaLabel && !done ? ariaLabel : undefined}>
      <span aria-live="polite">{done ? "Copied" : label}</span>
    </button>
  );
}
