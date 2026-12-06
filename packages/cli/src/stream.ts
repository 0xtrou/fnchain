// Streaming output: results are printed as they arrive instead of after the last one, so a long
// `logs list --all`, a `logs tail` or a `call --batch` over thousands of inputs starts showing
// output at once and holds only what is in flight in memory. In `--json` mode each result is one
// line of JSON (NDJSON), ready for `jq -c` or another program reading line by line.
import { createInterface } from "node:readline";
import type { Column } from "./output";
import { type Paint, padEnd, width } from "./tui/color";

/** Lines of a stream, read as they come. Blank lines are skipped; `n` is the 1-based line number. */
export async function* lines(input: NodeJS.ReadableStream): AsyncGenerator<{ n: number; text: string }> {
  const rl = createInterface({ input, crlfDelay: Infinity });
  let n = 0;
  try {
    for await (const text of rl) {
      n++;
      if (text.trim()) yield { n, text };
    }
  } finally {
    rl.close();
  }
}

/**
 * Run `fn` over `items` with at most `limit` in flight, calling `emit` with each result. With
 * `ordered`, results are emitted in input order (a slow item holds back the ones after it, and at most
 * `limit * 4` finished results wait in memory); otherwise as soon as each finishes. Reading the source
 * pauses while the pool is full, so memory stays flat however long the input is.
 */
export async function pool<T, R>(items: AsyncIterable<T>, limit: number, fn: (item: T) => Promise<R>, emit: (r: R) => void, ordered = false, stop?: () => boolean): Promise<void> {
  const running = new Set<Promise<void>>();
  const done = new Map<number, R>();
  let next = 0;
  let index = 0;
  const window = limit * 4;
  const flush = () => {
    while (done.has(next)) {
      emit(done.get(next)!);
      done.delete(next++);
    }
  };
  for await (const item of items) {
    if (stop?.()) break;
    const i = index++;
    const p: Promise<void> = fn(item).then((r) => {
      if (ordered) {
        done.set(i, r);
        flush();
      } else emit(r);
    });
    const tracked = p.finally(() => running.delete(tracked));
    running.add(tracked);
    while (running.size >= limit || (ordered && i - next >= window)) await Promise.race(running);
  }
  await Promise.all(running);
}

/**
 * A table printed row by row. Column widths are fixed up front (from `widths` or the header), longer
 * cells are cut with "…", so rows line up without waiting for all of them.
 */
export class StreamTable<T> {
  private started = false;
  constructor(
    private readonly cols: (Column<T> & { width: number })[],
    private readonly c: Paint,
    private readonly out: (s: string) => void,
  ) {}

  private line(vals: string[]): string {
    return vals
      .map((v, i) => {
        const col = this.cols[i]!;
        const cut = width(v) > col.width ? `${truncate(v, col.width - 1)}…` : v;
        if (col.align === "right") return " ".repeat(Math.max(0, col.width - width(cut))) + cut;
        return i === vals.length - 1 ? cut : padEnd(cut, col.width);
      })
      .join("  ")
      .trimEnd();
  }

  row(r: T): void {
    if (!this.started) {
      this.started = true;
      this.out(this.c.muted(this.line(this.cols.map((col) => col.head))));
    }
    this.out(this.line(this.cols.map((col) => col.get(r))));
  }

  get empty(): boolean {
    return !this.started;
  }
}

/** Cut plain or coloured text to `w` visible characters, keeping escape sequences intact. */
export function truncate(s: string, w: number): string {
  let out = "";
  let seen = 0;
  for (let i = 0; i < s.length; ) {
    const esc = /^\x1b\[[0-9;]*m/.exec(s.slice(i));
    if (esc) {
      out += esc[0];
      i += esc[0].length;
      continue;
    }
    const ch = String.fromCodePoint(s.codePointAt(i)!);
    if (seen >= w) break;
    out += ch;
    seen++;
    i += ch.length;
  }
  return s.includes("\x1b[") ? `${out}\x1b[0m` : out;
}
