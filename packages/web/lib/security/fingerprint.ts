// Client fingerprint (ADR-033): the TypeScript twin of
// packages/security/core/src/fingerprint.rs. The same request gives the same
// id in both, so a fingerprint seen on the web can be banned on the Workers.
// Only clients that are not browser-like may ever be banned by fingerprint.

export interface CfLike {
  tlsVersion?: unknown;
  tlsCipher?: unknown;
  tlsClientCiphersSha1?: unknown;
  tlsClientExtensionsSha1?: unknown;
  tlsClientHelloLength?: unknown;
  httpProtocol?: unknown;
  asn?: unknown;
  asOrganization?: unknown;
  country?: unknown;
  city?: unknown;
  colo?: unknown;
}

export interface Fingerprint {
  fp: string;
  browserLike: boolean;
  components: Record<string, string>;
}

export const PROFILE_HEADERS = [
  "user-agent",
  "accept",
  "accept-language",
  "accept-encoding",
  "sec-ch-ua",
  "sec-ch-ua-mobile",
  "sec-ch-ua-platform",
  "sec-fetch-site",
  "sec-fetch-mode",
  "sec-fetch-dest",
  "upgrade-insecure-requests",
] as const;

const TOOL_UA =
  /(?:curl|wget|python-requests|python-urllib|aiohttp|httpx|go-http-client|okhttp|java\/|libwww|perl|ruby|php\/|axios|node-fetch|undici|zgrab|masscan|nmap|nikto|sqlmap|nuclei|wpscan|dirbuster|gobuster|ffuf|feroxbuster|httpie|scrapy|headlesschrome|phantomjs|zmap|censys)/i;

export const isToolUserAgent = (ua: string | null): boolean => !ua || TOOL_UA.test(ua);

export const isBrowserLike = (headers: Headers): boolean => {
  const ua = headers.get("user-agent");
  if (isToolUserAgent(ua) || !/mozilla\//i.test(ua ?? "")) return false;
  return headers.has("sec-fetch-mode") || headers.has("sec-ch-ua");
};

const str = (v: unknown): string => (typeof v === "string" ? v : typeof v === "number" ? String(v) : "");
const hex = (b: ArrayBuffer): string => Array.from(new Uint8Array(b), (x) => x.toString(16).padStart(2, "0")).join("");

export const fingerprint = async (headers: Headers, cf: CfLike | undefined): Promise<Fingerprint> => {
  const c = cf ?? {};
  const components: Record<string, string> = {
    tlsVersion: str(c.tlsVersion),
    tlsCipher: str(c.tlsCipher),
    tlsCiphers: str(c.tlsClientCiphersSha1),
    tlsExtensions: str(c.tlsClientExtensionsSha1),
    tlsHelloLength: str(c.tlsClientHelloLength),
    httpProtocol: str(c.httpProtocol),
  };
  for (const name of PROFILE_HEADERS) components[`h:${name}`] = Array.from(headers.get(name) ?? "").slice(0, 256).join("");
  const material = Object.keys(components)
    .sort()
    .map((k) => `${k}=${components[k]}`)
    .join("\n");
  const digest = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(material));
  return { fp: hex(digest).slice(0, 32), browserLike: isBrowserLike(headers), components };
};

/** Where the request came from: evidence only, never part of the fingerprint id. */
export const networkOf = (cf: CfLike | undefined): Record<string, string | number> => {
  const out: Record<string, string | number> = {};
  if (typeof cf?.asn === "number") out.asn = cf.asn;
  if (str(cf?.asOrganization)) out.as_organization = str(cf?.asOrganization);
  if (str(cf?.country)) out.country = str(cf?.country);
  if (str(cf?.city)) out.city = str(cf?.city);
  if (str(cf?.colo)) out.colo = str(cf?.colo);
  return out;
};
