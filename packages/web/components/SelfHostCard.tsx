import { GITHUB_URL } from "@/lib/site";

// The home hero's right column: the four commands that deploy Fnchain to your own Cloudflare account
// (docs/self-host.md has the full guide).
const STEPS = [
  { c: "# clone and install", k: false },
  { c: `git clone ${GITHUB_URL}`, k: true },
  { c: "cd fnchain && bun install", k: true },
  { c: "# your hosts and Cloudflare ids", k: false },
  { c: "cp deploy/example.json deploy/local.json", k: true },
  { c: "# build, migrate and deploy every Worker", k: false },
  { c: "bun scripts/deploy.ts", k: true },
];

export function SelfHostCard() {
  return (
    <div className="selfhost-card" aria-label="Deploy Fnchain to your own Cloudflare account">
      <div className="selfhost-bar">
        <span />
        <span />
        <span />
        <b>self-host</b>
      </div>
      <pre className="selfhost-code">
        {STEPS.map((s) => (
          <code key={s.c} className={s.k ? "" : "c"}>
            {s.k ? <span className="k">$ </span> : null}
            {s.c}
            {"\n"}
          </code>
        ))}
      </pre>
    </div>
  );
}
