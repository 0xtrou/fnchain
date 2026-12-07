import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { ConsentForm } from "@/components/ConsentForm";
import { AuthHead, AuthIcon, AuthPage, SignedInAs } from "@/components/AuthCard";
import { withSession } from "@/lib/api";
import { isApiError } from "@/lib/api/errors";
import type { OAuthClientInfo, OAuthParams } from "@/lib/api/types";

export const metadata: Metadata = privateMetadata("Connect an app");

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
    <AuthPage>
      {info ? (
        <>
          <AuthHead
            icon={
              <div className="auth-pair" aria-hidden="true">
                <span className="consent-app">{info.client_name[0]}</span>
                <span className="consent-link">⇄</span>
                <span className="mark" />
              </div>
            }
            title={`Connect ${info.client_name}`}
            sub={`${info.client_name} wants access to your Snapfzz account.`}
          />
          <ConsentForm params={params} clientName={info.client_name} scopes={info.scopes} verified={info.verified} warning={info.warning ?? null} host={info.redirect_host} />
          <SignedInAs email={email} back={back} />
        </>
      ) : (
        <>
          <AuthHead icon={<AuthIcon name="alert" tone="bad" />} title="Cannot connect this app" sub={problem} />
          <div className="auth-actions">
            <Link className="btn dark" href="/app/connections">Connected apps</Link>
          </div>
        </>
      )}
    </AuthPage>
  );
}
