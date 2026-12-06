import { describe, expect, test } from "bun:test";
import { LIMITS, scopeIcon } from "../components/ConsentParts";
import { OAUTH_SCOPES } from "../lib/oauth";

describe("consent parts", () => {
  test("daily limits keep their amounts and full accessible labels", () => {
    expect(LIMITS.map((l) => l.cents)).toEqual([100, 500, 2500, null]);
    expect(LIMITS.map((l) => l.label)).toEqual(["$1 a day", "$5 a day", "$25 a day", "No limit"]);
  });

  test("every known scope has its own icon, unknown scopes fall back to a check", () => {
    const icons = OAUTH_SCOPES.map((s) => scopeIcon(s.id));
    expect(new Set(icons).size).toBe(OAUTH_SCOPES.length);
    expect(icons).not.toContain(scopeIcon("unknown_scope"));
  });
});
