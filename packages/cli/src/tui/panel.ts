// Information screens: the Fnchain mark beside a block of facts, in a rounded frame. Used by bare
// `fnchain`, `fnchain auth status` and `fnchain --version`. Without colour or on a narrow terminal the
// mark is left out and the facts stay readable.
import { type Depth, type Paint, padEnd, paint, width } from "./color";
import { SIZE, logo } from "./logo";

export type Fact = { label: string; value: string } | { section: string } | { gap: true };

export type PanelOptions = { title: string; subtitle?: string; facts: Fact[]; footer?: string[]; columns?: number };

/** Labels line up within each block; a section heading or a gap starts a new block. */
function factLines(facts: Fact[], c: Paint): string[] {
  const widths: number[] = [];
  let start = 0;
  facts.forEach((f, i) => {
    const last = i === facts.length - 1;
    if (!("label" in f) || last) {
      const end = "label" in f ? i + 1 : i;
      const w = Math.max(0, ...facts.slice(start, end).map((x) => ("label" in x ? width(x.label) : 0)));
      for (let j = start; j < end; j++) widths[j] = w;
      start = i + 1;
    }
  });
  return facts.map((f, i) => {
    if ("gap" in f) return "";
    if ("section" in f) return c.bold(f.section);
    return `${c.muted(padEnd(f.label, widths[i] ?? 0))}  ${f.value}`;
  });
}

function frame(lines: string[], c: Paint): string[] {
  const inner = Math.max(...lines.map(width));
  const edge = (s: string) => c.rgb([90, 90, 90], s);
  return [edge(`╭${"─".repeat(inner + 4)}╮`), ...lines.map((l) => `${edge("│")}  ${padEnd(l, inner)}  ${edge("│")}`), edge(`╰${"─".repeat(inner + 4)}╯`)];
}

export function panel(o: PanelOptions, depth: Depth): string {
  const c = paint(depth);
  const head = [`${c.bold(c.brand("Fnchain"))} ${c.bold(o.title)}`, ...(o.subtitle ? [c.muted(o.subtitle)] : []), ""];
  const right = [...head, ...factLines(o.facts, c)];
  const cols = o.columns ?? process.stdout.columns ?? (Number(process.env.COLUMNS) || 100);
  const rightWidth = Math.max(...right.map(width));
  const fits = depth !== 0 && SIZE + rightWidth + 11 <= cols;
  const mark = fits ? logo(depth) : [];
  const markWidth = mark.length ? width(mark[0]!) : 0;
  const withMark = mark.length > 0;

  let body: string[];
  if (withMark) {
    const rows = Math.max(mark.length, right.length);
    const top = Math.max(0, Math.floor((rows - right.length) / 2));
    const markTop = Math.max(0, Math.floor((rows - mark.length) / 2));
    body = Array.from({ length: rows }, (_, i) => {
      const m = mark[i - markTop] ?? " ".repeat(markWidth);
      const r = right[i - top] ?? "";
      return `${m}   ${r}`;
    });
  } else {
    body = right;
  }
  const out = depth === 0 ? body.map((l) => l.trimEnd()) : frame(body, c);
  if (o.footer?.length) out.push("", ...o.footer.map((l) => (depth === 0 ? l : `  ${l}`)));
  return out.join("\n");
}

/** A status dot and word, coloured by tone. */
export function badge(c: Paint, tone: "ok" | "warn" | "bad" | "info" | "muted", text: string): string {
  const f = tone === "muted" ? c.muted : c[tone];
  return `${f("●")} ${text}`;
}
