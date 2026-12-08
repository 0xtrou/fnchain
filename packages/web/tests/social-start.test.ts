import { describe, expect, test } from "bun:test";
import { NextRequest } from "next/server";
import { GET, POST } from "../app/auth/social/[provider]/route";

const ctx = (provider: string) => ({ params: Promise.resolve({ provider }) });
const post = (body: Record<string, string>, headers: Record<string, string> = {}) =>
  new NextRequest("http://localhost:3000/auth/social/google", {
    method: "POST",
    headers: { host: "localhost:3000", ...headers },
    body: new URLSearchParams(body),
  });

describe("social sign-in start", () => {
  test("passes the Turnstile token and the browser hash to the auth Worker, never the cookie value", async () => {
    const res = await POST(post({ next: "/app/keys", "cf-turnstile-response": "tok123" }), ctx("google"));
    expect(res.status).toBe(303);
    const to = new URL(res.headers.get("location") ?? "");
    expect(to.pathname).toBe("/v1/auth/social/google/start");
    expect(to.searchParams.get("turnstile")).toBe("tok123");
    expect(to.searchParams.get("next")).toBe("/app/keys");
    expect(to.searchParams.get("browser")).toMatch(/^[0-9a-f]{64}$/);
    expect(res.headers.get("set-cookie")).toContain("snapfzz_link_browser=");
  });

  test("a form without a token still goes to the Worker, which refuses it", async () => {
    const res = await POST(post({ next: "/app" }), ctx("google"));
    expect(new URL(res.headers.get("location") ?? "").searchParams.has("turnstile")).toBe(false);
  });

  test("a plain link carries no token either", async () => {
    const res = await GET(new NextRequest("http://localhost:3000/auth/social/x?next=/app"), ctx("x"));
    expect(new URL(res.headers.get("location") ?? "").searchParams.has("turnstile")).toBe(false);
  });

  test("a form posted from another site is refused", async () => {
    const res = await POST(post({ "cf-turnstile-response": "t" }, { origin: "https://evil.example" }), ctx("google"));
    expect(res.status).toBe(403);
  });

  test("same-origin POST from a no-referrer page (Origin: null + Sec-Fetch-Site: same-origin) succeeds", async () => {
    const res = await POST(
      post({ next: "/app", "cf-turnstile-response": "tok" }, { origin: "null", "sec-fetch-site": "same-origin" }),
      ctx("google"),
    );
    expect(res.status).toBe(303);
    expect(new URL(res.headers.get("location") ?? "").searchParams.get("turnstile")).toBe("tok");
  });

  test("Origin: null without Sec-Fetch-Site: same-origin, cross-site fetch, or malformed Origin is refused", async () => {
    const cases: Record<string, string>[] = [
      { origin: "null" },
      { origin: "null", "sec-fetch-site": "cross-site" },
      { "sec-fetch-site": "cross-site" },
      { origin: "not-a-url" },
    ];
    for (const headers of cases) {
      const res = await POST(post({ "cf-turnstile-response": "t" }, headers), ctx("google"));
      expect(res.status).toBe(403);
    }
  });

  test("an unknown provider goes back to the sign-in page", async () => {
    const res = await POST(post({ "cf-turnstile-response": "t" }), ctx("myspace"));
    expect(new URL(res.headers.get("location") ?? "").pathname).toBe("/signin");
  });

  test("a next path outside the site is replaced", async () => {
    const res = await POST(post({ next: "//evil.example", "cf-turnstile-response": "t" }), ctx("google"));
    expect(new URL(res.headers.get("location") ?? "").searchParams.get("next")).toBe("/app");
  });
});
