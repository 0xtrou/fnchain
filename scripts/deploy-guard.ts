// What a production deploy must never carry: dev mode. `ENVIRONMENT` must be
// `production`, and no variable or secret whose name starts with `DEV_` may be
// deployed (DEV_MODE, DEV_PAYMENTS). The Workers refuse to serve with an
// unknown environment, and read dev behaviour only from ENVIRONMENT=dev plus
// DEV_MODE=1, which `bun run dev:stack` writes to .dev.vars and nothing else.

/** Problems with the settings a Worker would be deployed with. Empty when fine. */
export function productionProblems(
  name: string,
  vars: Record<string, string>,
  secrets: string[],
  tomlText: string,
): string[] {
  const out: string[] = [];
  if (vars.ENVIRONMENT !== 'production') {
    out.push(`${name}: ENVIRONMENT must be "production" in the deploy config, got ${JSON.stringify(vars.ENVIRONMENT)}`);
  }
  for (const k of [...Object.keys(vars), ...secrets]) {
    if (/^DEV_/.test(k)) out.push(`${name}: ${k} is a dev-only setting and cannot be deployed`);
  }
  // `*` accepts any Turnstile hostname: the local stack only (scripts/dev.ts).
  if ((vars.TURNSTILE_HOSTNAMES ?? '').split(',').some((h) => h.trim() === '*')) {
    out.push(`${name}: TURNSTILE_HOSTNAMES = * is for the local stack only; list your own hosts`);
  }
  // The generated wrangler.toml must not bring dev settings of its own.
  let table = '';
  for (const line of tomlText.split('\n')) {
    const t = line.trim();
    const header = /^\[\[?([^\]]+)\]\]?$/.exec(t);
    if (header) table = header[1]!;
    if (table !== 'vars') continue;
    const m = /^([A-Za-z_][A-Za-z0-9_]*)\s*=\s*"?([^"#]*)"?/.exec(t);
    if (!m) continue;
    if (/^DEV_/.test(m[1]!)) out.push(`${name}: wrangler.toml [vars] sets ${m[1]}`);
    if (m[1] === 'ENVIRONMENT' && m[2]!.trim() !== 'production') {
      out.push(`${name}: wrangler.toml [vars] sets ENVIRONMENT = ${m[2]!.trim()}`);
    }
  }
  return out;
}

/** Throws with every problem when the Worker's settings are not production-safe. */
export function assertProduction(name: string, vars: Record<string, string>, secrets: string[], tomlText: string): void {
  const problems = productionProblems(name, vars, secrets, tomlText);
  if (problems.length > 0) throw new Error(`refusing to deploy:\n  ${problems.join('\n  ')}`);
}
