import type { Metadata } from "next";
import { logout } from "@/app/app/actions";
import { PasskeysManager } from "@/components/PasskeysManager";
import { withSession } from "@/lib/api";

export const metadata: Metadata = { title: "Security" };

export default async function SecurityPage() {
  const { me, passkeys } = await withSession(
    async (api, t) => ({ me: await api.me(t), passkeys: (await api.listPasskeys(t)).passkeys }),
    "/account/security",
  );
  return (
    <>
      <div className="page-head"><div><h1>Security</h1><p>How you sign in to Fnchain.</p></div></div>
      <section className="card panel" style={{ padding: 20, maxWidth: 720 }}>
        <h2 style={{ fontSize: 16 }}>Sign-in</h2>
        <dl className="spec">
          <div><dt>Email</dt><dd>{me.account.email}</dd></div>
        </dl>
        <p className="muted" style={{ fontSize: 14 }}>
          Sign in with an email link, Google, Apple or X. Each one opens this account when its verified email matches. There is no password to lose.
        </p>
      </section>
      <section className="card panel stack" style={{ padding: 20, maxWidth: 720, gap: 14 }}>
        <div>
          <h2 style={{ fontSize: 16 }}>Passkeys</h2>
          <p className="muted" style={{ fontSize: 14 }}>Sign in with Face ID, Touch ID, Windows Hello or a security key. Add one on each device you use.</p>
        </div>
        <PasskeysManager passkeys={passkeys} />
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
