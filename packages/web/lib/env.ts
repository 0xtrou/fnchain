export function env(name: string): string | undefined {
  const v = process.env[name];
  return v && v.length > 0 ? v : undefined;
}

export function isMock(): boolean {
  const v = env("FNCHAIN_MOCK");
  return v === "1" || v === "true";
}

export function origin(name: "FNCHAIN_AUTH_ORIGIN" | "FNCHAIN_BILLING_ORIGIN" | "FNCHAIN_READ_ORIGIN" | "FNCHAIN_API_ORIGIN"): string {
  const defaults = {
    FNCHAIN_AUTH_ORIGIN: "http://127.0.0.1:8788",
    FNCHAIN_BILLING_ORIGIN: "http://127.0.0.1:8789",
    FNCHAIN_READ_ORIGIN: "http://127.0.0.1:8790",
    FNCHAIN_API_ORIGIN: "http://127.0.0.1:8787",
  } as const;
  return (env(name) ?? defaults[name]).replace(/\/$/, "");
}

/** The current time. FNCHAIN_NOW (RFC 3339) pretends it is another moment, to preview a promotion. */
export function now(): Date {
  const override = env("FNCHAIN_NOW");
  if (override) {
    const t = Date.parse(override);
    if (!Number.isNaN(t)) return new Date(t);
  }
  return new Date();
}
