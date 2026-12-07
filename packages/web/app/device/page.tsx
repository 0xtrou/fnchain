import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";
import { DeviceForm } from "@/components/DeviceForm";
import { AuthHead, AuthIcon, AuthPage, SignedInAs } from "@/components/AuthCard";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { DeviceInfo } from "@/lib/api/types";

export const metadata: Metadata = privateMetadata("Sign in the CLI");

type SP = Record<string, string | string[] | undefined>;
const one = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v);

function CodeForm({ value, problem }: { value: string; problem: string | null }) {
  return (
    <form action="/device" method="get" className="auth-body">
      <div className="auth-field">
        <label htmlFor="code" className="sr">Code from your terminal</label>
        <input id="code" name="code" className="input auth-code-input" defaultValue={value} placeholder="XXXX-XXXX" autoComplete="off" autoCapitalize="characters" spellCheck={false} maxLength={12} required aria-invalid={problem ? true : undefined} aria-describedby={problem ? "code-err" : undefined} />
        {problem && <p id="code-err" className="auth-err" role="alert">{problem}</p>}
      </div>
      <div className="auth-actions">
        <button type="submit" className="btn dark">Continue</button>
      </div>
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
    <AuthPage>
      {info ? (
        <DeviceForm code={info.user_code} clientName={info.client_name} scopes={info.scopes} />
      ) : (
        <>
          <AuthHead icon={<AuthIcon name="terminal" />} title="Sign in to the Snapfzz CLI" sub="Enter the code shown in your terminal." />
          <CodeForm value={code} problem={problem} />
        </>
      )}
      <SignedInAs email={email} back={back} />
    </AuthPage>
  );
}
