export function env(name: string): string | undefined {
  const v = process.env[name];
  return v && v.length > 0 ? v : undefined;
}

export function isMock(): boolean {
  const v = env("SNAPFZZ_MOCK");
  return v === "1" || v === "true";
}

export function origin(name: "SNAPFZZ_AUTH_ORIGIN" | "SNAPFZZ_BILLING_ORIGIN" | "SNAPFZZ_READ_ORIGIN" | "SNAPFZZ_API_ORIGIN"): string {
  const defaults = {
    SNAPFZZ_AUTH_ORIGIN: "http://127.0.0.1:8788",
    SNAPFZZ_BILLING_ORIGIN: "http://127.0.0.1:8789",
    SNAPFZZ_READ_ORIGIN: "http://127.0.0.1:8790",
    SNAPFZZ_API_ORIGIN: "http://127.0.0.1:8787",
  } as const;
  return (env(name) ?? defaults[name]).replace(/\/$/, "");
}

/** The current time. SNAPFZZ_NOW (RFC 3339) pretends it is another moment, to preview a promotion. */
export function now(): Date {
  const override = env("SNAPFZZ_NOW");
  if (override) {
    const t = Date.parse(override);
    if (!Number.isNaN(t)) return new Date(t);
  }
  return new Date();
}
