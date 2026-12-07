import { describe, expect, mock, test } from "bun:test";
import { renderToStaticMarkup } from "react-dom/server";
import config from "../next.config";
import { TURNSTILE_FIELD, signinCsp, turnstileSize, turnstileTheme, turnstileToken } from "../lib/turnstile";

// The server action pulls in next/headers; the form only needs its shape.
mock.module("../app/signin/actions", () => ({
  sendMagicLink: async () => ({}),
  passkeyStart: async () => ({}),
  passkeyFinish: async () => ({}),
}));
mock.module("next/navigation", () => ({ useRouter: () => ({ replace() {} }) }));

const { SignInForm } = await import("../components/SignInForm");

const links = [{ id: "google" as const, label: "Google", href: "/auth/social/google?next=%2Fapp" }];

describe("turnstile helpers", () => {
  test("the token comes from the cf-turnstile-response field, trimmed", () => {
    const f = new FormData();
    expect(turnstileToken(f)).toBeUndefined();
    f.set(TURNSTILE_FIELD, "  abc ");
    expect(turnstileToken(f)).toBe("abc");
    f.set(TURNSTILE_FIELD, "   ");
    expect(turnstileToken(f)).toBeUndefined();
    expect(TURNSTILE_FIELD).toBe("cf-turnstile-response");
  });

  test("narrow cards get the compact widget, the rest flexible", () => {
    expect(turnstileSize(288)).toBe("compact");
    expect(turnstileSize(299)).toBe("compact");
    expect(turnstileSize(300)).toBe("flexible");
    expect(turnstileSize(356)).toBe("flexible");
  });

  test("the widget follows the site theme first, the system second", () => {
    expect(turnstileTheme("dark", false)).toBe("dark");
    expect(turnstileTheme("light", true)).toBe("light");
    expect(turnstileTheme(undefined, true)).toBe("dark");
    expect(turnstileTheme("odd", false)).toBe("light");
  });
});

describe("sign-in page headers", () => {
  test("/signin allows Turnstile's script and frame, stays unframable, and nothing else foreign", async () => {
    const rules = (await config.headers?.()) ?? [];
    const all = rules.filter((r) => r.source === "/signin");
    const last = all[all.length - 1];
    const csp = last?.headers.find((h) => h.key === "Content-Security-Policy")?.value ?? "";
    expect(csp).toContain("frame-ancestors 'none'");
    expect(csp).toMatch(/script-src [^;]*https:\/\/challenges\.cloudflare\.com/);
    expect(csp).toMatch(/frame-src https:\/\/challenges\.cloudflare\.com(;|$)/);
    expect(csp).not.toContain("*");
    expect(signinCsp(false)).not.toContain("unsafe-eval");
    expect(signinCsp(true)).toContain("unsafe-eval");
  });
});

describe("sign-in form", () => {
  test("carries the token field in the email form and in every social button", () => {
    const html = renderToStaticMarkup(<SignInForm next="/app" links={links} siteKey="1x00000000000000000000AA" />);
    // The email form and one social form each hold a token field, empty until the widget answers.
    expect(html.match(/name="cf-turnstile-response"/g)?.length).toBe(2);
    expect(html).toContain('method="post"');
    expect(html).toContain('action="/auth/social/google?next=%2Fapp"');
    expect(html).toContain('aria-label="Security check"');
  });

  test("shows the fixed error text it was given, without a widget when no site key is set", () => {
    const html = renderToStaticMarkup(
      <SignInForm next="/app" links={[]} initialError="The security check failed. Complete it and try again." />,
    );
    expect(html).toContain("The security check failed. Complete it and try again.");
    expect(html).not.toContain("Security check");
  });
});
