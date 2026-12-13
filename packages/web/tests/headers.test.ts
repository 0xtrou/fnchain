import { describe, expect, test } from "bun:test";
import config from "../next.config";
import { STATUS_URL } from "../lib/site";

describe("headers on signed-in and sign-in pages", () => {
  test("none can be framed or pass its URL on", async () => {
    const rules = (await config.headers?.()) ?? [];
    for (const path of ["/app", "/account", "/signin", "/auth", "/oauth", "/pay", "/mock"]) {
      for (const source of [path, `${path}/:path*`]) {
        const rule = rules.find((r) => r.source === source);
        expect(rule, source).toBeDefined();
        const h = Object.fromEntries((rule?.headers ?? []).map((x) => [x.key, x.value]));
        expect(h["X-Frame-Options"]).toBe("DENY");
        expect(h["Content-Security-Policy"]).toContain("frame-ancestors 'none'");
        expect(h["Referrer-Policy"]).toBe("no-referrer");
      }
    }
  });

  test("every page gets the baseline, and the signed-in rules come after it so they win", async () => {
    const rules = (await config.headers?.()) ?? [];
    const all = rules.findIndex((r) => r.source === "/:path*");
    expect(all).toBe(0);
    const h = Object.fromEntries((rules[all]?.headers ?? []).map((x) => [x.key, x.value]));
    expect(h["X-Content-Type-Options"]).toBe("nosniff");
    expect(h["Referrer-Policy"]).toBe("strict-origin-when-cross-origin");
    expect(h["Strict-Transport-Security"]).toContain("max-age=");
    expect(rules.findIndex((r) => r.source === "/app")).toBeGreaterThan(all);
  });
});

describe("redirects", () => {
  test("/status goes to the deployment's status page only when one is configured", async () => {
    const rules = (await config.redirects?.()) ?? [];
    if (STATUS_URL) expect(rules).toContainEqual({ source: "/status", destination: STATUS_URL, permanent: false });
    else expect(rules.some((r) => r.source === "/status")).toBe(false);
  });
});
