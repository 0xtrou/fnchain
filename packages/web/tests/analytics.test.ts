import { afterEach, describe, expect, test } from "bun:test";
import { analyticsLoading, configureAnalytics, track } from "../lib/analytics/client";
import { consentCookie, effectiveConsent, parseConsent, privacySignal } from "../lib/analytics/consent";
import { BUILTIN_EVENTS, EVENT_PROPS, allowedProps, copyEventFor, docsSearchProps } from "../lib/analytics/events";
import { assetsHost, forwardIngest, posthogHost, uiHost, upstreamUrl } from "../lib/analytics/proxy";
import { replayAllowed, routeClass, textAllowed } from "../lib/analytics/routes";
import { sanitizeEvent, sanitizePath, sanitizeUrl, stripElementText, type CaptureLike } from "../lib/analytics/sanitize";
import { analyticsSettings } from "../lib/analytics/settings";

const ev = (event: string, url: string, extra: Record<string, unknown> = {}): CaptureLike => ({
  event,
  properties: { $current_url: url, $pathname: new URL(url).pathname, token: "phc_x", distinct_id: "d", ...extra },
});

describe("URL sanitiser", () => {
  test("drops token-bearing query params everywhere and keeps campaign params", () => {
    const u = sanitizeUrl("https://fn.localhost/pricing?token=abc&key=sk_live_1&code=xyz&next=%2Fapp&state=s&utm_source=x&ref=hn#plans");
    expect(u).toBe("https://fn.localhost/pricing?utm_source=x&ref=hn#plans");
  });
  test("strips query and hash on sensitive routes", () => {
    expect(sanitizeUrl("https://app.fn.localhost/auth/callback?token=magic123&next=/app")).toBe("https://app.fn.localhost/auth/callback");
    expect(sanitizeUrl("https://app.fn.localhost/signin?next=%2Fapp%2Fkeys&utm_source=x#x")).toBe("https://app.fn.localhost/signin");
    expect(sanitizeUrl("https://app.fn.localhost/device?user_code=ABCD-EFGH")).toBe("https://app.fn.localhost/device");
    expect(sanitizeUrl("https://app.fn.localhost/oauth/authorize?client_id=c&code_challenge=x&state=y")).toBe("https://app.fn.localhost/oauth/authorize");
  });
  test("replaces tokens, ids, addresses and hashes in paths", () => {
    expect(sanitizePath("/pay/pl_8f7a6b5c4d3e2f1a")).toBe("/pay/[token]");
    expect(sanitizePath("/app/approvals/apr_123")).toBe("/app/approvals/[id]");
    expect(sanitizePath("/app/logs/req_abc")).toBe("/app/logs/[id]");
    expect(sanitizePath("/x/0x00000000219ab540356cbb839cbe05303d7705fa")).toBe("/x/[redacted]");
    expect(sanitizePath("/x/5VERv8NMvzbJMEkV8xnrLkEaWRtSz9CosKDYjCJjBRnbJLgp8uirBgmQpjKhoR4tjF3ZpRzrFmBV6UjKdiSZkQUW")).toBe("/x/[redacted]");
    expect(sanitizePath("/x/someone%40mail.com")).toBe("/x/[redacted]");
    expect(sanitizePath("/docs/api/evm.tx.decode")).toBe("/docs/api/evm.tx.decode");
  });
  test("non-http and broken values do not pass through", () => {
    expect(sanitizeUrl("javascript:alert(1)")).toBe("");
    expect(sanitizeUrl("/signin?next=/app")).toBe("/signin");
  });
  test("autocapture chains lose text and attributes off the text-ok pages", () => {
    const chain = 'button.btn:text="0xabc"nth-child="1"attr__class="btn"href="/signin?next=/app"';
    expect(stripElementText(chain)).toBe('button.btn:nth-child="1"href="/signin"');
  });
});

describe("before_send", () => {
  test("declined sends nothing at all", () => {
    expect(sanitizeEvent(ev("$pageview", "https://fn.localhost/"), "declined")).toBeNull();
    expect(sanitizeEvent(ev("sign_in", "https://fn.localhost/app"), "declined")).toBeNull();
  });
  test("sensitive routes keep a bare pageview only", () => {
    const pv = sanitizeEvent(ev("$pageview", "https://app.fn.localhost/auth/callback?token=t"), "accepted");
    expect(pv?.properties.$current_url).toBe("https://app.fn.localhost/auth/callback");
    for (const name of ["$autocapture", "$snapshot", "sign_in", "$identify"]) {
      expect(sanitizeEvent(ev(name, "https://app.fn.localhost/signin?next=/app"), "accepted")).toBeNull();
      expect(sanitizeEvent(ev(name, "https://app.fn.localhost/device"), "accepted")).toBeNull();
      expect(sanitizeEvent(ev(name, "https://app.fn.localhost/app/approvals/apr_1"), "accepted")).toBeNull();
    }
  });
  test("app routes send no autocapture or replay, even after consent", () => {
    expect(sanitizeEvent(ev("$autocapture", "https://app.fn.localhost/app/keys", { $el_text: "sk_live_x" }), "accepted")).toBeNull();
    expect(sanitizeEvent(ev("$snapshot", "https://app.fn.localhost/app"), "accepted")).toBeNull();
    expect(sanitizeEvent(ev("api_key_created", "https://app.fn.localhost/app/keys", { mode: "live" }), "accepted")?.properties.mode).toBe("live");
  });
  test("before a choice: pageviews and product events, no autocapture, no identify", () => {
    expect(sanitizeEvent(ev("$pageview", "https://fn.localhost/"), "unset")).not.toBeNull();
    expect(sanitizeEvent(ev("install_prompt_copied", "https://fn.localhost/"), "unset")).not.toBeNull();
    expect(sanitizeEvent(ev("$autocapture", "https://fn.localhost/"), "unset")).toBeNull();
    expect(sanitizeEvent(ev("$identify", "https://fn.localhost/app"), "unset")).toBeNull();
  });
  test("unknown events and undeclared properties are dropped; emails are redacted", () => {
    expect(sanitizeEvent(ev("api_called", "https://fn.localhost/"), "accepted")).toBeNull();
    expect(sanitizeEvent(ev("$exception", "https://fn.localhost/"), "accepted")).toBeNull();
    const out = sanitizeEvent(ev("jackpot_spin", "https://fn.localhost/jackpot", { prize_tier: "rare", email: "a@b.co", address: "0xabc", $title: "Hi a@b.co" }), "unset");
    expect(out?.properties.prize_tier).toBe("rare");
    expect(out?.properties.email).toBeUndefined();
    expect(out?.properties.address).toBeUndefined();
    expect(out?.properties.$title).toBe("Hi [redacted]");
    expect(out?.properties.$geoip_disable).toBe(true);
  });
  test("person properties and referrers are cleaned too", () => {
    const e = { ...ev("$pageview", "https://fn.localhost/"), $set_once: { $initial_current_url: "https://app.fn.localhost/auth/callback?token=t", $initial_referrer: "https://x.com/?token=1" } };
    const out = sanitizeEvent({ ...e, properties: { ...e.properties, $referrer: "https://app.fn.localhost/signin?next=/app/keys" } }, "accepted");
    expect(out?.properties.$referrer).toBe("https://app.fn.localhost/signin");
    expect(out?.$set_once?.$initial_current_url).toBe("https://app.fn.localhost/auth/callback");
    expect(out?.$set_once?.$initial_referrer).toBe("https://x.com/");
  });
  test("autocapture on a playground page keeps no text", () => {
    const out = sanitizeEvent(ev("$autocapture", "https://fn.localhost/docs/api/evm.tx.decode", { $el_text: "0xdeadbeef", $elements_chain: 'pre:text="0xdead"' }), "accepted");
    expect(out?.properties.$el_text).toBeUndefined();
    expect(String(out?.properties.$elements_chain)).not.toContain("0xdead");
  });
});

describe("event allowlist", () => {
  test("is the short list in events.ts", () => {
    expect(Object.keys(EVENT_PROPS).sort()).toEqual(
      ["api_key_created", "cli_command_copied", "docs_search", "draw_pulled", "install_prompt_copied", "jackpot_spin", "mcp_setup_copied", "plan_changed", "plan_checkout_started", "sign_in", "sign_up", "topup_started"].sort(),
    );
    expect([...BUILTIN_EVENTS].sort()).toEqual(["$autocapture", "$identify", "$pageview", "$rageclick", "$set", "$snapshot"]);
  });
  test("keeps only declared, coarse values", () => {
    expect(allowedProps("plan_checkout_started", { plan_id: "pro", billing: "year", email: "a@b.co" })).toEqual({ plan_id: "pro", billing: "year" });
    expect(allowedProps("plan_changed", { plan_id: "PRO user@x.com", from_plan_id: "lite" })).toEqual({ from_plan_id: "lite" });
    expect(allowedProps("api_key_created", { mode: "live", key: "sk_live_abc" })).toEqual({ mode: "live" });
  });
  test("docs search sends the query only when it is an API id", () => {
    expect(docsSearchProps("decode my tx 0xabc", 3)).toEqual({ query_length: 18, result_count: 3 });
    expect(docsSearchProps("EVM.tx.decode", 1)).toEqual({ query_length: 13, result_count: 1, api_id: "evm.tx.decode" });
  });
  test("copy events by page; keys and curl examples send none", () => {
    expect(copyEventFor("/docs/mcp")).toBe("mcp_setup_copied");
    expect(copyEventFor("/app/connections")).toBe("mcp_setup_copied");
    expect(copyEventFor("/docs/cli")).toBe("cli_command_copied");
    expect(copyEventFor("/app/keys")).toBeNull();
    expect(copyEventFor("/docs/api/evm.tx.decode")).toBeNull();
  });
});

describe("routes", () => {
  test("classes", () => {
    expect(routeClass("/signin")).toBe("sensitive");
    expect(routeClass("/app/approvals/x")).toBe("sensitive");
    expect(routeClass("/app/keys")).toBe("app");
    expect(routeClass("/account/security")).toBe("app");
    expect(routeClass("/pricing")).toBe("public");
    expect(routeClass("/application")).toBe("public");
    expect(textAllowed("/pricing")).toBe(true);
    expect(textAllowed("/docs/api/evm.tx.decode")).toBe(false);
    expect(replayAllowed("/")).toBe(true);
    expect(replayAllowed("/docs/api/evm.tx.decode")).toBe(false);
    expect(replayAllowed("/app")).toBe(false);
    expect(replayAllowed("/device")).toBe(false);
  });
});

describe("consent", () => {
  test("stored choice, privacy signals and the shared cookie", () => {
    expect(parseConsent("a=1; fnchain_consent=accepted")).toBe("accepted");
    expect(parseConsent("fnchain_consent=maybe")).toBe("unset");
    expect(privacySignal({ doNotTrack: "1" })).toBe(true);
    expect(privacySignal({ globalPrivacyControl: true })).toBe(true);
    expect(privacySignal({ doNotTrack: null })).toBe(false);
    expect(effectiveConsent("unset", true)).toBe("declined");
    expect(effectiveConsent("accepted", true)).toBe("accepted");
    expect(consentCookie("accepted", "app.fn.localhost", true, { site: "fn.localhost", platform: "app.fn.localhost" })).toContain("Domain=fn.localhost");
    expect(consentCookie("accepted", "other.localhost", true, { site: "fn.localhost", platform: "app.fn.localhost" })).not.toContain("Domain");
    expect(consentCookie("declined", "localhost", false)).not.toContain("Domain");
  });
});

describe("no key, no analytics", () => {
  const saved = { key: process.env.NEXT_PUBLIC_POSTHOG_KEY };
  afterEach(() => {
    if (saved.key === undefined) delete process.env.NEXT_PUBLIC_POSTHOG_KEY;
    else process.env.NEXT_PUBLIC_POSTHOG_KEY = saved.key;
  });
  test("settings are null without a valid project key, and set with one", () => {
    delete process.env.NEXT_PUBLIC_POSTHOG_KEY;
    expect(analyticsSettings()).toBeNull();
    process.env.NEXT_PUBLIC_POSTHOG_KEY = "not-a-key";
    expect(analyticsSettings()).toBeNull();
    process.env.NEXT_PUBLIC_POSTHOG_KEY = "phc_abcdefghijklmnopqrstuvwxyz";
    expect(analyticsSettings()).toEqual({ key: "phc_abcdefghijklmnopqrstuvwxyz", uiHost: "https://us.posthog.com" });
  });
  test("track loads nothing without settings or after a decline", () => {
    configureAnalytics(null, "unset");
    track("sign_in");
    expect(analyticsLoading()).toBe(false);
    configureAnalytics({ key: "phc_abcdefghijklmnopqrstuvwxyz", uiHost: "https://us.posthog.com" }, "declined");
    track("sign_in");
    expect(analyticsLoading()).toBe(false);
  });
});

describe("reverse proxy", () => {
  test("hosts: US cloud by default, https only", () => {
    expect(posthogHost(undefined)).toBe("https://us.i.posthog.com");
    expect(posthogHost("http://evil.test")).toBe("https://us.i.posthog.com");
    expect(assetsHost("https://us.i.posthog.com")).toBe("https://us-assets.i.posthog.com");
    expect(uiHost("https://eu.i.posthog.com")).toBe("https://eu.posthog.com");
    expect(upstreamUrl(new URL("https://fn.localhost/ingest/e/?compression=gzip-js"), "https://us.i.posthog.com")).toBe("https://us.i.posthog.com/e/?compression=gzip-js");
    expect(upstreamUrl(new URL("https://fn.localhost/ingest/static/recorder.js?v=1"), "https://us.i.posthog.com")).toBe("https://us-assets.i.posthog.com/static/recorder.js?v=1");
  });
  test("forwards the body but never cookies, auth or the visitor IP", async () => {
    let seen: { url: string; headers: Headers; body: string } | null = null;
    const fake = (async (url: string, init: RequestInit) => {
      seen = { url, headers: new Headers(init.headers), body: new TextDecoder().decode(init.body as ArrayBuffer) };
      return new Response("{}", { status: 200, headers: { "content-type": "application/json", "set-cookie": "x=1" } });
    }) as unknown as typeof fetch;
    const req = new Request("https://app.fn.localhost/ingest/e/", {
      method: "POST",
      body: "data",
      headers: { cookie: "fnchain_session=secret", authorization: "Bearer x", "cf-connecting-ip": "203.0.113.9", "content-type": "text/plain" },
    });
    const res = await forwardIngest(req, "https://us.i.posthog.com", fake);
    expect(res.status).toBe(200);
    expect(res.headers.get("set-cookie")).toBeNull();
    const s = seen as unknown as { url: string; headers: Headers; body: string };
    expect(s.url).toBe("https://us.i.posthog.com/e/");
    expect(s.body).toBe("data");
    expect(s.headers.get("cookie")).toBeNull();
    expect(s.headers.get("authorization")).toBeNull();
    expect(s.headers.get("x-forwarded-for")).toBeNull();
    expect(s.headers.get("cf-connecting-ip")).toBeNull();
    expect(s.headers.get("content-type")).toBe("text/plain");
  });
  test("refuses other methods", async () => {
    const res = await forwardIngest(new Request("https://fn.localhost/ingest/e/", { method: "DELETE" }), "https://us.i.posthog.com");
    expect(res.status).toBe(405);
  });
});

describe("legal pages", () => {
  test("the privacy policy covers analytics and cookies without naming vendors", async () => {
    const { legalDocs } = await import("../lib/legal");
    const text = JSON.stringify(legalDocs.privacy);
    expect(legalDocs.privacy?.sections.some((s) => s.id === "cookies")).toBe(true);
    expect(text).toContain("third-party service providers");
    expect(text).toContain("Global Privacy Control");
    expect(text).not.toMatch(/PostHog|Cloudflare|Stripe|Polar/i);
    expect(JSON.stringify(legalDocs.terms)).toContain("product-measurement tools");
  });
});
