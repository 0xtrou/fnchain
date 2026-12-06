// What an address has to look like: a hex prefix, a hex suffix, or leading zero bytes. Compiled to
// per-byte (index, mask, value) checks so the hot loop does no string work.
export type Constraint = { index: number; mask: number; value: number };
export type Pattern = { prefix: string; suffix: string };

function clean(s: string | undefined, what: string): string {
  const h = (s ?? "").toLowerCase().replace(/^0x/, "");
  if (!/^[0-9a-f]*$/.test(h)) throw new Error(`${what} must be hex characters (0-9, a-f).`);
  return h;
}

export function pattern(o: { prefix?: string; suffix?: string; zeroBytes?: number; pattern?: string }): Pattern {
  let prefix = clean(o.prefix, "--prefix");
  let suffix = clean(o.suffix, "--suffix");
  if (o.pattern !== undefined) {
    const [a = "", b = "", ...more] = o.pattern.split("...");
    if (more.length) throw new Error("--pattern takes PREFIX, ...SUFFIX or PREFIX...SUFFIX.");
    prefix += clean(a, "--pattern");
    suffix += clean(b, "--pattern");
  }
  if (o.zeroBytes !== undefined) {
    if (prefix) throw new Error("--leading-zero-bytes cannot be combined with a prefix.");
    if (!Number.isInteger(o.zeroBytes) || o.zeroBytes < 1 || o.zeroBytes > 20) throw new Error("--leading-zero-bytes must be a whole number from 1 to 20.");
    prefix = "00".repeat(o.zeroBytes);
  }
  if (!prefix && !suffix) throw new Error("Give a pattern: --prefix, --suffix, --pattern or --leading-zero-bytes.");
  if (prefix.length + suffix.length > 40) throw new Error("The prefix and suffix together are longer than an address (40 hex characters).");
  return { prefix, suffix };
}

/** Expected attempts: each hex character that has to match multiplies the work by 16. */
export const difficulty = (p: Pattern): number => 16 ** (p.prefix.length + p.suffix.length);

export function compile(p: Pattern): Constraint[] {
  const cs: Constraint[] = [];
  const nib = (pos: number, v: number) => {
    const index = pos >> 1;
    const high = pos % 2 === 0;
    const mask = high ? 0xf0 : 0x0f;
    const value = high ? v << 4 : v;
    const c = cs.find((x) => x.index === index);
    if (!c) {
      cs.push({ index, mask, value });
      return;
    }
    if ((c.value ^ value) & c.mask & mask) throw new Error("The prefix and suffix overlap and disagree.");
    c.mask |= mask;
    c.value |= value;
  };
  for (let i = 0; i < p.prefix.length; i++) nib(i, Number.parseInt(p.prefix[i]!, 16));
  const start = 40 - p.suffix.length;
  for (let i = 0; i < p.suffix.length; i++) nib(start + i, Number.parseInt(p.suffix[i]!, 16));
  return cs;
}

export function matches(addr: Uint8Array, cs: Constraint[]): boolean {
  for (const c of cs) if ((addr[c.index]! & c.mask) !== c.value) return false;
  return true;
}
