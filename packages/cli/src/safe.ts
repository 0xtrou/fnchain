// Text from the server is shown in a terminal, so it must not be able to drive the terminal. Key names,
// ticket messages and stored request bodies are written by people and agents; an escape sequence in
// them could recolour, hide or rewrite what is on screen, set the window title or plant a link. Every
// string that comes back from the API goes through `scrub` before a command sees it. `--json` output
// is already safe (JSON escapes control characters), and `snapfzz call` prints API output unchanged.

// C0 controls except tab and newline, DEL, C1 controls, and the bidirectional overrides and isolates
// that can reorder what a line appears to say.
const UNSAFE = /[\u0000-\u0008\u000b-\u001f\u007f-\u009f‪-‮⁦-⁩]/g;

export function clean(s: string): string {
  return s.replace(UNSAFE, "");
}

/** A copy of `v` with every string cleaned. Keys are cleaned too. */
export function scrub<T>(v: T, depth = 0): T {
  if (typeof v === "string") return clean(v) as T;
  if (depth > 64 || v === null || typeof v !== "object") return v;
  if (Array.isArray(v)) return v.map((x) => scrub(x, depth + 1)) as T;
  const out: Record<string, unknown> = {};
  for (const [k, x] of Object.entries(v as Record<string, unknown>)) out[clean(k)] = scrub(x, depth + 1);
  return out as T;
}
