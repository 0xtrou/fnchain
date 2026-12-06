"use client";

import { useState } from "react";
import { CheckIcon, CopyIcon } from "./LogsParts";

/** The text as formatted JSON when it is JSON (a cut body is not, and shows as it is). */
export function pretty(text: string): string {
  try {
    return JSON.stringify(JSON.parse(text), null, 2);
  } catch {
    return text;
  }
}

/** An icon button that copies `text`. The name is the tooltip and the aria-label. */
export function CopyIconButton({ text, label, start }: { text: string; label: string; start?: boolean }) {
  const [done, setDone] = useState(false);
  return (
    <button
      type="button"
      className={start ? "lg-act start" : "lg-act"}
      data-tip={done ? "Copied" : label}
      aria-label={label}
      onClick={async () => {
        try {
          await navigator.clipboard.writeText(text);
          setDone(true);
          setTimeout(() => setDone(false), 1500);
        } catch {
          // clipboard blocked: nothing to do
        }
      }}
    >
      {done ? <CheckIcon /> : <CopyIcon />}
    </button>
  );
}

/** A body as formatted JSON, with a copy button above it. */
export function JsonBlock({ title, text, note }: { title: string; text: string; note?: string }) {
  const shown = pretty(text);
  return (
    <div className="stack" style={{ gap: 8 }}>
      <div className="lg-sec-head">
        <h3>{title}</h3>
        {text !== "" && <CopyIconButton text={shown} label={`Copy ${title.toLowerCase()}`} />}
      </div>
      {text === "" ? <p className="lg-note">No body.</p> : <pre className="lg-pre" tabIndex={0}>{shown}</pre>}
      {note && <p className="lg-note">{note}</p>}
    </div>
  );
}
