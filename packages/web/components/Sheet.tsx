"use client";

import { useEffect, useId, useRef } from "react";

/**
 * A side sheet (bottom sheet on small screens) for every form with a submit
 * button. The page shows only the button that opens it; the form, its fields,
 * errors and the submit button live in the sheet.
 */
export function Sheet({
  open,
  onClose,
  title,
  description,
  children,
  footer,
  onSubmit,
}: {
  open: boolean;
  onClose: () => void;
  title: string;
  description?: React.ReactNode;
  children: React.ReactNode;
  footer?: React.ReactNode;
  onSubmit?: (e: React.FormEvent) => void;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const descId = useId();

  useEffect(() => {
    const d = ref.current;
    if (!d) return;
    if (open && !d.open) d.showModal();
    if (!open && d.open) d.close();
  }, [open]);

  const body = (
    <>
      <header className="sheet-head">
        <div>
          <h2 id={titleId}>{title}</h2>
          {description && <p id={descId} className="muted">{description}</p>}
        </div>
        <button type="button" className="ia" aria-label="Close" onClick={onClose}>
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>
        </button>
      </header>
      <div className="sheet-body">{children}</div>
      {footer && <footer className="sheet-foot">{footer}</footer>}
    </>
  );

  return (
    <dialog
      ref={ref}
      className="sheet"
      aria-labelledby={titleId}
      aria-describedby={description ? descId : undefined}
      onClose={onClose}
      onClick={(e) => {
        if (e.target === ref.current) onClose();
      }}
    >
      {open && (onSubmit ? <form className="sheet-inner" onSubmit={onSubmit}>{body}</form> : <div className="sheet-inner">{body}</div>)}
    </dialog>
  );
}
