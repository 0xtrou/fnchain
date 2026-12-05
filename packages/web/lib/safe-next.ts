/** Longest destination kept after sign-in. Same limit as the identity Worker. */
const MAX_NEXT = 200;

/**
 * Only allow same-site relative paths as a post-sign-in destination.
 * Rejects a second leading slash, any backslash, and anything outside printable ASCII:
 * browsers drop tabs and newlines inside URLs, so "/<tab>/evil.com" would become "//evil.com".
 */
export function safeNext(next: string | null | undefined, fallback = "/app"): string {
  if (!next || next.length > MAX_NEXT || !next.startsWith("/") || next.startsWith("//")) return fallback;
  if (!/^[\x21-\x7e]+$/.test(next) || next.includes("\\")) return fallback;
  return next;
}
