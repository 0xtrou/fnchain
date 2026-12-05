import type { Metadata } from "next";
import Link from "next/link";
import { SignInForm } from "@/components/SignInForm";
import { Logo } from "@/components/Logo";
import { ThemeToggle } from "@/components/ThemeToggle";
import { safeNext } from "@/lib/safe-next";

export const metadata: Metadata = { title: "Sign in" };

export default async function SignInPage({ searchParams }: { searchParams: Promise<{ next?: string; error?: string }> }) {
  const sp = await searchParams;
  return (
    <div className="center-page">
      <div className="center-top">
        <Logo />
        <ThemeToggle />
      </div>
      <div className="card center-card">
        <h1 style={{ fontSize: 24, lineHeight: "32px", fontWeight: 600, textAlign: "center" }}>Sign in or create an account</h1>
        <SignInForm next={safeNext(sp.next)} initialError={sp.error} />
      </div>
      <p className="muted" style={{ fontSize: 13, textAlign: "center", maxWidth: 400 }}>
        By continuing you agree to the{" "}
        <Link href="/legal/terms" style={{ textDecoration: "underline" }}>Terms</Link> and{" "}
        <Link href="/legal/privacy" style={{ textDecoration: "underline" }}>Privacy policy</Link>.
      </p>
    </div>
  );
}
