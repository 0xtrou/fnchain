"use client";

import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { TURNSTILE_ACTION, TURNSTILE_SCRIPT, turnstileSize, turnstileTheme } from "@/lib/turnstile";

type Api = {
  render(el: HTMLElement, opts: Record<string, unknown>): string;
  reset(id: string): void;
  remove(id: string): void;
};
declare global {
  interface Window {
    turnstile?: Api;
  }
}

let loading: Promise<Api> | undefined;
/** Load Cloudflare's script once per page. */
function loadApi(): Promise<Api> {
  if (window.turnstile) return Promise.resolve(window.turnstile);
  loading ??= new Promise<Api>((resolve, reject) => {
    const s = document.createElement("script");
    s.src = TURNSTILE_SCRIPT;
    s.async = true;
    s.onload = () => (window.turnstile ? resolve(window.turnstile) : reject(new Error("turnstile missing")));
    s.onerror = () => {
      loading = undefined;
      reject(new Error("turnstile script blocked"));
    };
    document.head.appendChild(s);
  });
  return loading;
}

const siteTheme = () =>
  turnstileTheme(document.documentElement.dataset.theme, matchMedia("(prefers-color-scheme: dark)").matches);

/** Follow the site's theme toggle. The widget cannot change theme, so it is drawn again. */
function watchTheme(change: () => void): () => void {
  const watch = new MutationObserver(change);
  watch.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  return () => watch.disconnect();
}

/**
 * The managed-mode widget. `onToken` gets a fresh single-use token, or null once it is spent,
 * expired or failed. Bump `resetKey` after every submit: a token works once.
 */
export function Turnstile({ siteKey, onToken, resetKey }: { siteKey: string; onToken: (token: string | null) => void; resetKey: number }) {
  const box = useRef<HTMLDivElement>(null);
  const widget = useRef<string | null>(null);
  const cb = useRef(onToken);
  useEffect(() => {
    cb.current = onToken;
  }, [onToken]);
  const theme = useSyncExternalStore<"light" | "dark" | null>(watchTheme, siteTheme, () => null);
  const [failed, setFailed] = useState(false);
  // Interaction-only: the box is 0px high until Cloudflare needs a click, then it takes a row.
  const [open, setOpen] = useState(false);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const watch = new ResizeObserver(() => setOpen(el.offsetHeight > 0));
    watch.observe(el);
    return () => watch.disconnect();
  }, []);

  useEffect(() => {
    const el = box.current;
    if (!el || !theme) return;
    let gone = false;
    setFailed(false);
    loadApi().then(
      (api) => {
        if (gone) return;
        cb.current(null);
        widget.current = api.render(el, {
          sitekey: siteKey,
          action: TURNSTILE_ACTION,
          theme,
          size: turnstileSize((el.closest(".auth-body") ?? el).clientWidth),
          appearance: "interaction-only",
          "response-field": false,
          callback: (t: string) => cb.current(t),
          "error-callback": () => {
            cb.current(null);
            return false;
          },
          "expired-callback": () => cb.current(null),
          "timeout-callback": () => cb.current(null),
        });
      },
      () => !gone && setFailed(true),
    );
    return () => {
      gone = true;
      if (widget.current && window.turnstile) window.turnstile.remove(widget.current);
      widget.current = null;
    };
  }, [siteKey, theme]);

  // A spent token is replaced by a new challenge.
  const first = useRef(true);
  useEffect(() => {
    if (first.current) {
      first.current = false;
      return;
    }
    cb.current(null);
    if (widget.current && window.turnstile) window.turnstile.reset(widget.current);
  }, [resetKey]);

  return (
    <div className="auth-turnstile" data-open={open || failed ? "" : undefined}>
      <div ref={box} aria-label="Security check" />
      {failed && (
        <span className="auth-err center" role="alert">
          The security check could not load. Allow challenges.cloudflare.com, then reload the page.
        </span>
      )}
    </div>
  );
}
