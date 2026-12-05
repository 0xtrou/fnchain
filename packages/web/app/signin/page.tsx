import type { Metadata } from "next";
import Link from "next/link";
import { SignInForm } from "@/components/SignInForm";
import { SocialSignIn, type SocialLink } from "@/components/SocialSignIn";
import { backend } from "@/lib/api";
import { isMock, origin } from "@/lib/env";
import { Logo } from "@/components/Logo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { safeNext } from "@/lib/safe-next";

export const metadata: Metadata = { title: "Sign in", robots: { index: false, follow: false } };

const PROVIDERS: { id: SocialLink["id"]; label: string }[] = [
  { id: "google", label: "Google" },
  { id: "apple", label: "Apple" },
  { id: "x", label: "X" },
];

/** The providers the auth Worker has keys for, each linked to its start URL. */
async function socialLinks(next: string): Promise<SocialLink[]> {
  const on = await backend()
    .providers()
    .then((r) => r.providers)
    .catch(() => null);
  if (!on) return [];
  const q = `?next=${encodeURIComponent(next)}`;
  const start = (id: string) =>
    isMock()
      ? `/mock/social/${id}${q}`
      : `${origin("SNAPFZZ_AUTH_ORIGIN")}/v1/auth/social/${id}/start${q}`;
  return PROVIDERS.filter((p) => on[p.id]).map((p) => ({
    ...p,
    href: start(p.id),
  }));
}

/** The only texts `?error=` can show. Unknown keys show nothing. */
const SIGNIN_ERRORS: Record<string, string> = {
  invalid_link: "This sign-in link is not valid or has expired. Request a new one.",
  other_browser: "Sign-in links work only in the browser that asked for them. Open the link there, or request a new one here.",
  failed: "Could not sign you in. Try again.",
  cancelled: "Sign-in was cancelled.",
  expired: "Sign-in took too long. Try again.",
  unavailable: "That sign-in option is not available right now.",
  no_email: "The provider did not share a verified email address.",
  too_many: "Too many sign-in attempts. Try again in an hour.",
};

export default async function SignInPage({
  searchParams,
}: {
  searchParams: Promise<{ next?: string; error?: string }>;
}) {
  const sp = await searchParams;
  const next = safeNext(sp.next);
  const links = await socialLinks(next);
  return (
    <div className="center-page">
      <div className="center-top">
        <Logo />
        <ThemeToggle />
      </div>
      <main className="center-main">
        <div className="card center-card">
          <h1
            style={{
              fontSize: 24,
              lineHeight: "32px",
              fontWeight: 600,
              textAlign: "center",
            }}
          >
            Sign in or create an account
          </h1>
          <SocialSignIn links={links} next={next} />
          <div className="auth-or">or</div>
          <SignInForm next={next} initialError={sp.error ? SIGNIN_ERRORS[sp.error] : undefined} />
        </div>
        <p
          className="muted"
          style={{ fontSize: 13, textAlign: "center", maxWidth: 400 }}
        >
          By continuing you agree to the{" "}
          <Link href="/legal/terms" style={{ textDecoration: "underline" }}>
            Terms
          </Link>{" "}
          and{" "}
          <Link href="/legal/privacy" style={{ textDecoration: "underline" }}>
            Privacy policy
          </Link>
          .
        </p>
      </main>
    </div>
  );
}
