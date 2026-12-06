import type { Metadata } from "next";
import Link from "next/link";
import { ConsentForm } from "@/components/ConsentForm";
import { Logo } from "@/components/Logo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { OAuthClientInfo, OAuthParams } from "@/lib/api/types";

export const metadata: Metadata = { title: "Connect an app", robots: { index: false } };

type SP = Record<string, string | string[] | undefined>;
const one = (v: string | string[] | undefined) => (Array.isArray(v) ? v[0] : v);

export default async function AuthorizePage({ searchParams }: { searchParams: Promise<SP> }) {
  const sp = await searchParams;
  const params: OAuthParams = {
    client_id: one(sp.client_id) ?? "",
    redirect_uri: one(sp.redirect_uri) ?? "",
    scope: one(sp.scope) ?? "",
    state: one(sp.state),
    code_challenge: one(sp.code_challenge),
    code_challenge_method: one(sp.code_challenge_method),
    response_type: one(sp.response_type),
    resource: one(sp.resource),
  };
  const back = `/oauth/authorize?${new URLSearchParams(Object.entries(params).filter(([, v]) => v) as [string, string][])}`;

  let info: OAuthClientInfo | null = null;
  let problem: string | null = null;
  let email = "";
  if (!params.client_id || !params.redirect_uri) {
    problem = "This link is missing details. Start the connection again from the app.";
  } else {
    try {
      const r = await withSession(async (api, t) => ({ info: await api.oauthInfo(t, params), me: await api.me(t) }), back);
      info = r.info;
      email = r.me.account.email;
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
        {info ? (
          <>
            <div className="consent-head">
              <span className="consent-app" aria-hidden="true">{info.client_name[0]}</span>
              <span className="consent-link" aria-hidden="true">⇄</span>
              <span className="mark" aria-hidden="true" style={{ width: 44, height: 44, borderRadius: 12 }} />
            </div>
            <div className="stack" style={{ gap: 6, textAlign: "center" }}>
              <h1 style={{ fontSize: 22, lineHeight: "30px", fontWeight: 600 }}>Allow {info.client_name} to use your Snapfzz account?</h1>
              <p className="muted" style={{ fontSize: 14 }}>
                Signed in as <b style={{ fontWeight: 500, color: "var(--ink)" }}>{email}</b>.{" "}
                <Link href={`/signin?next=${encodeURIComponent(back)}`} style={{ textDecoration: "underline" }}>Not you?</Link>
              </p>
            </div>
            <ConsentForm params={params} clientName={info.client_name} scopes={info.scopes} verified={info.verified} warning={info.warning ?? null} host={info.redirect_host} />
          </>
        ) : (
          <>
            <h1 style={{ fontSize: 22, lineHeight: "30px", fontWeight: 600 }}>Cannot connect this app</h1>
            <p className="muted">{problem}</p>
            <Link className="btn" href="/app/connections">Connected apps</Link>
          </>
        )}
      </div>
    </div>
  );
}
