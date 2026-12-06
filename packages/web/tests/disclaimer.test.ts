import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import path from "node:path";
import { DISCLAIMER, PAYMENT_REQUEST_NOTICE, legalDocs, legalNav } from "../lib/legal";

const rs = readFileSync(path.join(import.meta.dir, "../../shared/render/src/brand.rs"), "utf8");

describe("the use notice on generated images and documents", () => {
  test("is the same text on the legal pages and in the renderer", () => {
    const m = /pub const DISCLAIMER: &str = "([^"]+)";/.exec(rs);
    expect(m?.[1]).toBe(DISCLAIMER);
  });
  test("the payment request line is the same on the web and in the renderer", () => {
    const m = /pub const PAYMENT_REQUEST_NOTICE: &str = "([^"]+)";/.exec(rs);
    expect(m?.[1]).toBe(PAYMENT_REQUEST_NOTICE);
    expect(JSON.stringify(legalDocs.disclaimer)).toContain(PAYMENT_REQUEST_NOTICE);
  });
  test("appears in the terms and the disclaimer page", () => {
    for (const slug of ["terms", "disclaimer"]) {
      const text = JSON.stringify(legalDocs[slug]);
      expect(text).toContain(DISCLAIMER);
    }
  });
  test("the nav lists every document and the terms say the notice stays for white label", () => {
    expect(legalNav.map((n) => n.slug).sort()).toEqual(Object.keys(legalDocs).sort());
    expect(JSON.stringify(legalDocs.terms)).toContain("the notice stays");
  });
});
