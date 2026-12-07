// The web app calls billing from its server, so billing would see the web app's address instead of the
// visitor's. For the free jackpot's per-address cap (ADR-046) the visitor's address is forwarded, signed
// with CLIENT_IP_SECRET, as snapfzz_billing_core::jackpot::client_ip_sig: "<ms>.<hex HMAC-SHA256(secret, "<ms>.<ip>")>".
import { getCloudflareContext } from "@opennextjs/cloudflare";
import { headers } from "next/headers";

export const CLIENT_IP_HEADER = "Snapfzz-Client-Ip";
export const CLIENT_IP_SIG_HEADER = "Snapfzz-Client-Ip-Sig";

const hex = (buf: ArrayBuffer) => [...new Uint8Array(buf)].map((b) => b.toString(16).padStart(2, "0")).join("");

export async function clientIpSig(secret: string, ip: string, ms: number): Promise<string> {
  const key = await crypto.subtle.importKey("raw", new TextEncoder().encode(secret), { name: "HMAC", hash: "SHA-256" }, false, ["sign"]);
  return `${ms}.${hex(await crypto.subtle.sign("HMAC", key, new TextEncoder().encode(`${ms}.${ip}`)))}`;
}

/** The secret from the Worker env on Cloudflare, or process.env in `next dev`. */
function secret(): string | undefined {
  try {
    const v = (getCloudflareContext().env as unknown as { CLIENT_IP_SECRET?: string }).CLIENT_IP_SECRET;
    if (v) return v;
  } catch {
    // Not on Cloudflare.
  }
  return process.env.CLIENT_IP_SECRET || undefined;
}

/** Headers that carry the visitor's address to billing; empty when the address or the secret is missing. */
export async function clientIpHeaders(): Promise<Record<string, string>> {
  const ip = (await headers()).get("cf-connecting-ip")?.trim();
  const s = secret();
  if (!ip || !s || ip.length > 64) return {};
  return { [CLIENT_IP_HEADER]: ip, [CLIENT_IP_SIG_HEADER]: await clientIpSig(s, ip, Date.now()) };
}
