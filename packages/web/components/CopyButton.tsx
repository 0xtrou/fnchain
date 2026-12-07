"use client";

import { useState } from "react";

/** `label` can be an icon; then pass `ariaLabel` so the button has a name. */
export function CopyButton({ text, label = "Copy", ariaLabel, className = "btn sm", style }: { text: string; label?: React.ReactNode; ariaLabel?: string; className?: string; style?: React.CSSProperties }) {
  const [done, setDone] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(text);
      setDone(true);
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
