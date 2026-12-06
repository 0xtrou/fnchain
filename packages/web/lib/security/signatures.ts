// Severe-attack signatures for the web app (ADR-033): the TypeScript twin of
// packages/security/core/src/signatures.rs, ported from th.legal's
// runtime/security/signatures.ts. Same ids, same rules: a request that matches
// is an unambiguous probe no browser, customer or search engine sends.
// Matching runs on the normalised path. `/.well-known/*` is exempt from every
// signature except traversal. False positives are refused real people: every
// pattern is anchored to a path segment or an extension, and
// tests/security.test.ts checks every route of the site.

export interface SevereSignature {
  readonly id: string;
  readonly label: string;
  readonly test: (normalizedPath: string) => boolean;
}

/** Percent-decode up to 3 rounds (double and triple encoding), fold `\` to `/`, collapse `//`, lower-case. Never throws. */
export const normalizePath = (pathname: string): string => {
  let current = pathname;
  for (let round = 0; round < 3; round += 1) {
    if (!current.includes("%")) break;
    const next = current.replace(/%([0-9a-f]{2})/gi, (_, h: string) => String.fromCharCode(parseInt(h, 16)));
    if (next === current) break;
    current = next;
  }
  return current.replace(/\\/g, "/").replace(/\/{2,}/g, "/").toLowerCase();
};

/** Traversal or a null byte on the raw request target, before decoding could hide it. */
export const TRAVERSAL_RAW = /(?:\.\.[/\\]|%2e%2e|\.%2e|%2e\.|%252e|\.\.%2f|\.\.%5c|%00)/i;

const seg = (body: string): RegExp => new RegExp(`(?:^|/)${body}(?:/|$)`);

export const SEVERE_SIGNATURES: readonly SevereSignature[] = [
  { id: "dotenv", label: "Environment file probe (.env)", test: (p) => /(?:^|\/)\.env(?:[._-][^/]*)?(?:\/|$)/.test(p) },
  { id: "vcs", label: "Version-control metadata probe (.git, .svn, .hg)", test: (p) => /(?:^|\/)\.(?:git|svn|hg|bzr)(?:\/|$)/.test(p) },
  {
    id: "credentials",
    label: "Credential or config file probe",
    test: (p) =>
      /(?:^|\/)\.(?:aws|ssh|docker|kube|azure|gcloud)(?:\/|$)/.test(p) ||
      /(?:^|\/)\.config\/gcloud(?:\/|$)/.test(p) ||
      /(?:^|\/)(?:\.npmrc|\.pypirc|\.htpasswd|\.htaccess|\.netrc|\.bash_history|\.git-credentials|credentials\.json|secrets?\.(?:json|ya?ml)|docker-compose\.ya?ml|config\.(?:json|ya?ml|inc|bak))$/.test(p),
  },
  { id: "private-key", label: "Private key file probe", test: (p) => /(?:^|\/)id_(?:rsa|dsa|ecdsa|ed25519)(?:\.pub)?$/.test(p) || /[^/]\.(?:pem|key|p12|pfx|jks|keystore)$/.test(p) },
  { id: "php", label: "PHP endpoint probe (no Snapfzz host runs PHP)", test: (p) => /[^/]\.php[0-9]?(?:\/|$)/.test(p) || /[^/]\.phtml(?:\/|$)/.test(p) },
  { id: "wordpress", label: "WordPress probe", test: (p) => /(?:^|\/)(?:wp-(?:admin|login|content|includes|json|config|cron|trackback|signup)|wordpress|xmlrpc)(?:[./]|$)/.test(p) },
  { id: "db-admin", label: "Database admin tool probe", test: (p) => seg("(?:phpmyadmin|pma|myadmin|adminer|dbadmin|mysqladmin|sqlmanager)").test(p) },
  { id: "cgi", label: "CGI probe", test: (p) => seg("cgi-bin").test(p) || /[^/]\.cgi(?:\/|$)/.test(p) },
  {
    id: "server-stack",
    label: "Foreign server-stack probe (ASP, JSP, CFM, actuator)",
    test: (p) => /[^/]\.(?:aspx?|ashx|asmx|jspx?|do|action|cfm)(?:\/|$)/.test(p) || seg("(?:actuator|jolokia|manager/html|_ignition|telescope|solr|hnap1|boaform|owa|ecp|autodiscover)").test(p),
  },
  { id: "server-files", label: "Server internals probe", test: (p) => /(?:^|\/)(?:server-status|server-info|web\.config|web\.xml|nginx\.conf|httpd\.conf|phpinfo)(?:[./]|$)/.test(p) },
  { id: "exploit-path", label: "Known exploit path", test: (p) => /vendor\/phpunit|eval-stdin|\/shell$|\/shell\.|\/(?:cmd|c99|r57|webshell)(?:\.|\/|$)/.test(p) },
  {
    id: "dump",
    label: "Backup or dump file probe",
    test: (p) => /[^/]\.(?:sql|sqlite3?|db|bak|old|orig|swp|save)$/.test(p) || /(?:^|\/)(?:backup|dump|database)\.(?:zip|tar|tgz|gz|rar|7z|tar\.gz)$/.test(p),
  },
  { id: "system-file", label: "System file probe", test: (p) => /(?:^|\/)(?:etc\/(?:passwd|shadow|hosts)|proc\/self|windows\/system32)(?:\/|$)/.test(p) || /(?:^|\/)(?:win\.ini|boot\.ini)(?:\/|$)/.test(p) },
];

export const TRAVERSAL_SIGNATURE: SevereSignature = {
  id: "traversal",
  label: "Path traversal or null byte",
  test: (p) => /(?:^|\/)\.\.(?:\/|$)/.test(p) || p.includes("\u0000"),
};

/** The raw request target and path of a URL string, without a URL parser (which would remove `..` segments). */
export const splitUrl = (rawUrl: string): { target: string; path: string } | null => {
  const at = rawUrl.indexOf("://");
  if (at < 0) return null;
  const rest = rawUrl.slice(at + 3);
  const start = rest.search(/[/?#]/);
  const target = (start < 0 ? "" : rest.slice(start)).split("#")[0] ?? "";
  return { target, path: target.split("?")[0] ?? "" };
};

/** The first severe signature the URL matches, or null. `rawUrl` is the URL exactly as received. */
export const matchSevereSignature = (rawUrl: string): SevereSignature | null => {
  const parts = splitUrl(rawUrl);
  if (!parts) return null;
  if (TRAVERSAL_RAW.test(parts.target)) return TRAVERSAL_SIGNATURE;
  const normalized = normalizePath(parts.path);
  if (TRAVERSAL_SIGNATURE.test(normalized)) return TRAVERSAL_SIGNATURE;
  if (normalized.startsWith("/.well-known/")) return null;
  return SEVERE_SIGNATURES.find((s) => s.test(normalized)) ?? null;
};
