"use client";

import { useEffect, useId, useRef, useState } from "react";

/** How long the exit animation runs; matches `sheet-out` in base.css. */
const EXIT_MS = 200;

/**
 * A centered sheet for every form with a submit button. The page shows only
 * the button that opens it; the form, its fields, errors and the submit button
 * live in the sheet. `variant="pay"` is the payment sheet: a lit header, a
 * moving brand border and a footer note about the checkout.
 */
export function Sheet({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  onSubmit,
  variant = "default",
  eyebrow,
  note,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: React.ReactNode;
  children: React.ReactNode;
  footer?: React.ReactNode;
  onSubmit?: (e: React.FormEvent) => void;
  variant?: "default" | "pay";
  eyebrow?: string;
  note?: React.ReactNode;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const descId = useId();
  // Keep the content mounted while the exit animation plays.
  const [prevOpen, setPrevOpen] = useState(open);
  const [leaving, setLeaving] = useState(false);
  if (prevOpen !== open) {
    setPrevOpen(open);
    setLeaving(!open);
  }

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open) {
      d.removeAttribute("data-closing");
      if (!d.open) d.showModal();
      return;
    }
    if (!d.open) return;
    const reduced = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
    d.setAttribute("data-closing", "");
    const t = window.setTimeout(() => {
      d.close();
      d.removeAttribute("data-closing");
      setLeaving(false);
    }, reduced ? 0 : EXIT_MS);
    return () => window.clearTimeout(t);
  }, [open]);

  const pay = variant === "pay";
  const body = (
    <>
      <header className="sheet-head">
        {pay && (
          <span className="sheet-badge" aria-hidden="true">
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><path d="M13 2L4 14h7l-1 8 9-12h-7z" /></svg>
          </span>
        )}
        <div className="sheet-title">
          {eyebrow && <span className="sheet-eyebrow">{eyebrow}</span>}
          <h2 id={titleId}>{title}</h2>
          {description && <p id={descId} className="muted">{description}</p>}
        </div>
        <button type="button" className="ia sheet-x" aria-label="Close" onClick={onClose}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
        </button>
      </header>
      <div className="sheet-body">{children}</div>
      {footer && <footer className="sheet-foot">{footer}</footer>}
      {note && <p className="sheet-note">{note}</p>}
    </>
  );

  return (
    <dialog
      ref={ref}
      className={pay ? "sheet pay" : "sheet"}
      aria-labelledby={titleId}
      aria-describedby={description ? descId : undefined}
      onCancel={(e) => {
        e.preventDefault();
        onClose();
      }}
      onClose={() => {
        if (open) onClose();
      }}
      onClick={(e) => {
        if (e.target === ref.current) onClose();
      }}
    >
      {(open || leaving) && (onSubmit ? <form className="sheet-inner" onSubmit={onSubmit}>{body}</form> : <div className="sheet-inner">{body}</div>)}
    </dialog>
  );
}
