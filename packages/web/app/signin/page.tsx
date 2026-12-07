import type { Metadata } from "next";
import { privateMetadata } from "@/lib/seo/metadata";
import Link from "next/link";
import { SignInForm } from "@/components/SignInForm";
import type { SocialLink } from "@/components/SocialSignIn";
import { backend } from "@/lib/api";
import { isMock } from "@/lib/env";
import { AuthPage } from "@/components/AuthCard";
import { safeNext } from "@/lib/safe-next";
import { turnstileSiteKey } from "@/lib/turnstile";

export const metadata: Metadata = privateMetadata("Sign in");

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
      : `/auth/social/${id}${q}`;
  return PROVIDERS.filter((p) => on[p.id]).map((p) => ({
    ...p,
    href: start(p.id),
  }));
}

/** The only texts `?error=` can show. Unknown keys show nothing. */
const SIGNIN_ERRORS: Record<string, string> = {
  invalid_link: "This link is invalid or expired. Send a new one.",
  other_browser: "Open the link in the browser that asked for it, or send a new one.",
  failed: "Could not sign you in. Try again.",
  cancelled: "Sign-in was cancelled.",
  expired: "Sign-in took too long. Try again.",
  unavailable: "That sign-in option is not available right now.",
  no_email: "The provider did not share a verified email address.",
  too_many: "Too many sign-in attempts. Try again in an hour.",
  turnstile: "The security check failed. Complete it and try again.",
  turnstile_retry: "The security check could not be verified. Try again in a moment.",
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
    <AuthPage>
      <SignInForm next={next} links={links} siteKey={turnstileSiteKey()} initialError={sp.error ? SIGNIN_ERRORS[sp.error] : undefined} />
      <p className="auth-legal">
        By continuing you agree to the <Link href="/legal/terms">Terms</Link> and <Link href="/legal/privacy">Privacy policy</Link>.
      </p>
    </AuthPage>
  );
}
