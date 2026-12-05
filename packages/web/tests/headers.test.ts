import { describe, expect, test } from "bun:test";
import config from "../next.config";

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
});
