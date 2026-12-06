import type { Metadata } from "next";
import Link from "next/link";
import { DeviceForm } from "@/components/DeviceForm";
import { Logo } from "@/components/Logo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { DeviceInfo } from "@/lib/api/types";

export const metadata: Metadata = { title: "Sign in the CLI", robots: { index: false } };

type SP = Record<string, string | string[] | undefined>;
const one = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v);

function CodeForm({ value, problem }: { value: string; problem: string | null }) {
  return (
    <form action="/device" method="get" className="stack" style={{ gap: 12 }}>
      <label className="label" htmlFor="code">Code from your terminal</label>
      <input id="code" name="code" className="input mono" defaultValue={value} placeholder="XXXX-XXXX" autoComplete="off" autoCapitalize="characters" spellCheck={false} maxLength={12} required style={{ fontSize: 22, letterSpacing: 4, textAlign: "center" }} />
      {problem && <p className="form-error" role="alert">{problem}</p>}
      <button type="submit" className="btn dark">Continue</button>
    </form>
  );
}

/** Device sign-in (ADR-038): the person types the code `snapfzz auth login` shows, then allows it. */
export default async function DevicePage({ searchParams }: { searchParams: Promise<SP> }) {
  const code = (one((await searchParams).code) ?? "").slice(0, 12);
  const back = code ? `/device?code=${encodeURIComponent(code)}` : "/device";
  let info: DeviceInfo | null = null;
  let problem: string | null = null;
  let email = "";
  // Signed in first, even before a code is typed: the code is checked against the account that enters it.
  const me = await withSession((api, t) => api.me(t), back);
  email = me.account.email;
  if (code) {
    try {
      info = await withSession((api, t) => api.deviceInfo(t, code), back);
    } catch (e) {
      if (isApiError(e)) problem = e.message;
      else throw e;
    }
  }

  return (
    <div className="center-page">
      <div className="center-top">
        <Logo />
        <ThemeToggle />
      </div>
      <div className="card center-card wide">
        <div className="stack" style={{ gap: 6, textAlign: "center" }}>
          <h1 style={{ fontSize: 22, lineHeight: "30px", fontWeight: 600 }}>{info ? `Allow ${info.client_name} to use your Snapfzz account?` : "Sign in the Snapfzz CLI"}</h1>
          <p className="muted" style={{ fontSize: 14 }}>
            Signed in as <b style={{ fontWeight: 500, color: "var(--ink)" }}>{email}</b>.{" "}
            <Link href={`/signin?next=${encodeURIComponent(back)}`} style={{ textDecoration: "underline" }}>Not you?</Link>
          </p>
        </div>
        {info ? (
          <>
            <p className="mono" aria-label="Code" style={{ fontSize: 28, letterSpacing: 6, textAlign: "center", margin: "8px 0" }}>{info.user_code}</p>
            <DeviceForm code={info.user_code} clientName={info.client_name} scopes={info.scopes} />
          </>
        ) : (
          <CodeForm value={code} problem={problem} />
        )}
      </div>
    </div>
  );
}
