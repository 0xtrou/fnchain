import { describe, expect, test } from "bun:test";
import { safeNext } from "../lib/safe-next";

describe("safeNext", () => {
  test("keeps same-site paths", () => {
    expect(safeNext("/app/keys?x=1#y")).toBe("/app/keys?x=1#y");
    expect(safeNext(null)).toBe("/app");
    expect(safeNext(undefined, "/x")).toBe("/x");
  });
  test("refuses anything a browser could read as another site", () => {
    for (const bad of [
      "//evil.com",
      "/\\evil.com",
      "/\\/evil.com",
      "/app\\x",
      "/\t/evil.com",
      "/\n/evil.com",
      "/\r/evil.com",
      "/ /evil.com",
      "/\u0000",
      "/\u007f",
      "/café",
      "/‮",
      "https://evil.com",
      "javascript:alert(1)",
      "app",
      "",
      "/" + "a".repeat(200),
    ]) {
      expect(safeNext(bad)).toBe("/app");
    }
  });
});
