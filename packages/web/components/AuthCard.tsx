import Link from "next/link";
import type { ReactNode } from "react";
import { Logo } from "./Logo";
import { ThemeToggle } from "./ThemeToggle";

/** The frame every sign-in and authorization screen shares: logo and theme on top, one centered card. */
export function AuthPage({ children, after }: { children: ReactNode; after?: ReactNode }) {
  return (
    <div className="center-page">
      <div className="center-top">
        <Logo />
        <ThemeToggle />
      </div>
      <main className="center-main">
        <div className="card auth-card">{children}</div>
        {after}
      </main>
    </div>
  );
}

/** Icon, a short title and at most one short line. */
export function AuthHead({ icon, title, sub }: { icon?: ReactNode; title: ReactNode; sub?: ReactNode }) {
  return (
    <div className="auth-head">
      {icon}
      <h1>{title}</h1>
      {sub && <p>{sub}</p>}
    </div>
  );
}

/** The account this screen acts for, with a way to switch. */
export function SignedInAs({ email, back }: { email: string; back: string }) {
  return (
    <p className="auth-foot">
      Signed in as <b>{email}</b> · <Link href={`/signin?next=${encodeURIComponent(back)}`}>Not you?</Link>
    </p>
  );
}

/** Fine print, closed by default. */
export function AuthDetails({ children, label = "Details" }: { children: ReactNode; label?: string }) {
  return (
    <details className="auth-details">
      <summary>{label}</summary>
      {children}
    </details>
  );
}

type GlyphName = "mail" | "terminal" | "check" | "x" | "alert" | "shield";
const GLYPHS: Record<GlyphName, string> = {
  mail: "M3 6h18v12H3zM3 7l9 6 9-6",
  terminal: "M4 5h16v14H4zM8 10l3 2-3 2M13 15h3",
  check: "M5 12.5l4.5 4.5L19 7.5",
  x: "M6 6l12 12M18 6L6 18",
  alert: "M12 4l9 16H3zM12 10v4M12 17h.01",
  shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6zM9 12l2 2 4-4",
};

/** The round tile above a title. */
export function AuthIcon({ name, tone }: { name: GlyphName; tone?: "ok" | "bad" }) {
  return (
    <span className={tone ? `auth-icon ${tone}` : "auth-icon"} aria-hidden="true">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
        <path d={GLYPHS[name]} />
      </svg>
    </span>
  );
}
