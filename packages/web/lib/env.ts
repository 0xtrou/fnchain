export function env(name: string): string | undefined {
  const v = process.env[name];
  return v && v.length > 0 ? v : undefined;
}

export function isMock(): boolean {
  const v = env("GBX_MOCK");
  return v === "1" || v === "true";
}

export function origin(name: "GBX_AUTH_ORIGIN" | "GBX_BILLING_ORIGIN" | "GBX_READ_ORIGIN" | "GBX_API_ORIGIN"): string {
  const defaults = {
    GBX_AUTH_ORIGIN: "http://127.0.0.1:8788",
    GBX_BILLING_ORIGIN: "http://127.0.0.1:8789",
    GBX_READ_ORIGIN: "http://127.0.0.1:8790",
    GBX_API_ORIGIN: "http://127.0.0.1:8787",
  } as const;
  return (env(name) ?? defaults[name]).replace(/\/$/, "");
}

/** The current time. GBX_NOW (RFC 3339) pretends it is another moment, to preview a promotion. */
export function now(): Date {
  const override = env("GBX_NOW");
  if (override) {
    const t = Date.parse(override);
    if (!Number.isNaN(t)) return new Date(t);
  }
  return new Date();
}
