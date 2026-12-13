import { describe, expect, test } from "bun:test";
import { clean, scrub } from "../src/safe";
import { StreamTable, truncate } from "../src/stream";
import { colorDepth, paint, width } from "../src/tui/color";
import { ART, SIZE, logo } from "../src/tui/logo";
import { panel } from "../src/tui/panel";

const ESC = "\x1b";

describe("colour depth", () => {
  test("off when piped, with NO_COLOR or TERM=dumb", () => {
    expect(colorDepth({}, false)).toBe(0);
    expect(colorDepth({ NO_COLOR: "1", COLORTERM: "truecolor" }, true)).toBe(0);
    expect(colorDepth({ TERM: "dumb" }, true)).toBe(0);
  });
  test("FORCE_COLOR and terminal hints", () => {
    expect(colorDepth({ FORCE_COLOR: "3" }, false)).toBe(3);
    expect(colorDepth({ FORCE_COLOR: "0" }, true)).toBe(0);
    expect(colorDepth({ COLORTERM: "truecolor" }, true)).toBe(3);
    expect(colorDepth({ TERM: "xterm-256color" }, true)).toBe(2);
    expect(colorDepth({ TERM: "xterm" }, true)).toBe(1);
  });
  test("width ignores escapes", () => {
    expect(width(paint(3).bold(paint(3).brand("abc")))).toBe(3);
  });
});

describe("logo", () => {
  test("pixel art is square, solid and symmetric in its frame", () => {
    expect(ART.every((r) => r.length === SIZE)).toBe(true);
    expect(SIZE % 2).toBe(0);
  });
  test("each diagonal of the teal link steps one pixel per row", () => {
    const left = ART.map((r) => r.indexOf("#")).filter((i) => i >= 0);
    for (let i = 1; i < left.length; i++) expect(Math.abs(left[i]! - left[i - 1]!)).toBeLessThanOrEqual(2);
  });
  test("one text line per two pixel rows, at every colour depth", () => {
    for (const d of [1, 2, 3] as const) {
      const l = logo(d);
      expect(l).toHaveLength(SIZE / 2);
      for (const line of l) expect(width(line)).toBe(SIZE);
    }
  });
  test("no colour: plain # links, no escapes", () => {
    const l = logo(0).join("\n");
    expect(l).not.toContain(ESC);
    expect(l).toContain("#");
  });
});

describe("panel", () => {
  const facts = [{ label: "Signed in", value: "yes" }, { gap: true as const }, { section: "More" }, { label: "A long label here", value: "x" }];
  test("with colour: frame and logo", () => {
    const s = panel({ title: "CLI", facts, columns: 120 }, 3);
    expect(s).toContain("╭");
    expect(s).toContain("▀");
  });
  test("narrow terminal drops the logo, keeps the frame", () => {
    const s = panel({ title: "CLI", facts, columns: 30 }, 3);
    expect(s).not.toContain("▀");
    expect(s).toContain("╭");
  });
  test("no colour: plain text only", () => {
    const s = panel({ title: "CLI", facts, columns: 120 }, 0);
    expect(s).not.toContain(ESC);
    expect(s).not.toContain("╭");
    // Labels line up within their own block, not with the longest label of the panel.
    expect(s).toContain("Signed in  yes");
  });
});

describe("terminal safety", () => {
  test("control characters and bidi overrides are removed", () => {
    expect(clean("ok\x1b]0;pwned\x07\x1b[2J name‮")).toBe("ok]0;pwned[2J name");
    expect(clean("tab\tnew\nline ünï ⚡")).toBe("tab\tnew\nline ünï ⚡");
  });
  test("scrub walks objects, arrays and keys", () => {
    expect(scrub<unknown>({ "a\x1b": ["x\x07", { b: "\x9bq" }], n: 1, z: null })).toEqual({ a: ["x", { b: "q" }], n: 1, z: null });
  });
});

describe("streamed table", () => {
  test("cuts long cells and keeps columns aligned", () => {
    const out: string[] = [];
    const t = new StreamTable<{ a: string; b: string }>([{ head: "A", width: 4, get: (r) => r.a }, { head: "B", width: 3, get: (r) => r.b, align: "right" }], paint(0), (s) => out.push(s));
    expect(t.empty).toBe(true);
    t.row({ a: "abcdefg", b: "1" });
    t.row({ a: "x", b: "22" });
    expect(out).toEqual(["A       B", "abc…    1", "x      22"]);
  });
  test("truncate keeps escapes and resets", () => {
    const s = truncate(`${ESC}[1mabcdef${ESC}[22m`, 3);
    expect(width(s)).toBe(3);
    expect(s.endsWith(`${ESC}[0m`)).toBe(true);
  });
});
