// Parts the OAuth consent and the CLI device sign-in share: the scope checklist, its fine print and the daily limit.
import type { ReactNode } from "react";
import { AuthDetails } from "./AuthCard";

export type Scope = { id: string; label: string; description: string };

export const LIMITS: { label: string; short: string; cents: number | null }[] = [
  { label: "$1 a day", short: "$1", cents: 100 },
  { label: "$5 a day", short: "$5", cents: 500 },
  { label: "$25 a day", short: "$25", cents: 2500 },
  { label: "No limit", short: "No limit", cents: null },
];

const SCOPE_ICONS: Record<string, string> = {
  apis: "M13 3L5 14h6l-1 7 8-11h-6z",
  usage: "M4 20V10M10 20V4M16 20v-8M22 20H2",
  pay_links: "M3 6h18v12H3zM3 10h18M7 15h3",
  console: "M4 5h16v14H4zM8 10l3 2-3 2M13 15h3",
};
const FALLBACK_ICON = "M5 12.5l4.5 4.5L19 7.5";

/** The icon path for a scope; a check for scopes this list does not know. */
export const scopeIcon = (id: string): string => SCOPE_ICONS[id] ?? FALLBACK_ICON;

/** What the app can do, one line each. */
export function ScopeList({ scopes }: { scopes: Scope[] }) {
  return (
    <ul className="auth-checks">
      {scopes.map((s) => (
        <li key={s.id}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
            <path d={scopeIcon(s.id)} />
          </svg>
          <span>{s.label}</span>
        </li>
      ))}
    </ul>
  );
}

/** What each scope means and how the limit works, behind one disclosure. */
export function ScopeDetails({ scopes, extra }: { scopes: Scope[]; extra?: ReactNode }) {
  return (
    <AuthDetails>
      <ul>
        {scopes.map((s) => (
          <li key={s.id}>
            <b>{s.label}.</b> {s.description}
          </li>
        ))}
        <li>Calls stop when the daily limit is reached. You can change it later in Connected apps.</li>
        {extra}
      </ul>
    </AuthDetails>
  );
}

/** The daily spend limit, as one row of segments. */
export function SpendLimit({ clientName, value, onChange }: { clientName: string; value: number | null; onChange: (cents: number | null) => void }) {
  return (
    <fieldset className="auth-limit">
      <legend>Daily spend limit for {clientName}</legend>
      <div className="seg-l" role="radiogroup" aria-label="Daily spend limit">
        {LIMITS.map((l) => (
          <button key={l.label} type="button" role="radio" aria-checked={value === l.cents} aria-label={l.label} onClick={() => onChange(l.cents)}>
            {l.short}
          </button>
        ))}
      </div>
    </fieldset>
  );
}
