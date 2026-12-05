import type { Metadata } from "next";
import { logout } from "@/app/app/actions";
import { withSession } from "@/lib/api";

export const metadata: Metadata = { title: "Security" };

export default async function SecurityPage() {
  const { me } = await withSession(async (api, t) => ({ me: await api.me(t) }), "/account/security");
  return (
    <>
      <div className="page-head"><div><h1>Security</h1><p>How you sign in to Gumpbox.</p></div></div>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <h2 style={{ fontSize: 16 }}>Sign-in</h2>
        <dl className="spec">
          <div><dt>Method</dt><dd>Email link</dd></div>
          <div><dt>Email</dt><dd>{me.account.email}</dd></div>
        </dl>
        <p className="muted" style={{ fontSize: 14 }}>We email you a one-time link each time you sign in. There is no password to lose.</p>
      </section>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <div>
          <h2 style={{ fontSize: 16 }}>This device</h2>
          <p className="muted" style={{ fontSize: 14 }}>Sign out here. Apps you connected keep working until you disconnect them in the console.</p>
        </div>
        <form action={logout}><button type="submit" className="btn sm">Sign out</button></form>
      </section>
    </>
  );
}
