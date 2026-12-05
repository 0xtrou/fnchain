"use client";

import { useState } from "react";

export function CopyButton({ text, label = "Copy", className = "btn sm", style }: { text: string; label?: string; className?: string; style?: React.CSSProperties }) {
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
    <button type="button" className={className} style={style} onClick={copy}>
      <span aria-live="polite">{done ? "Copied" : label}</span>
    </button>
  );
}
