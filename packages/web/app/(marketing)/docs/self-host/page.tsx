import { DocsLd } from "@/components/docs/DocsLd";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { DocsShell } from "@/components/DocsShell";
import { CodeBlock, DocsHead, SetupFacts, Step } from "@/components/docs/Setup";
import { GITHUB_URL, SELF_HOST_URL } from "@/lib/site";

export const metadata = metaFor("/docs/self-host");

const page = seoPage("/docs/self-host");

const link = { textDecoration: "underline" } as const;

// The short version of docs/self-host.md in the repository, which is the full guide (ADR-054).
export default function SelfHostPage() {
  return (
    <DocsShell
      active="/docs/self-host"
      toc={[
        { id: "prerequisites", label: "Prerequisites" },
        { id: "cloudflare", label: "Cloudflare resources" },
        { id: "config", label: "The deploy config" },
        { id: "deploy", label: "Deploy" },
        { id: "vps", label: "Optional VPS engine host" },
        { id: "local", label: "Run it locally" },
      ]}
    >
      <DocsLd path="/docs/self-host" title={page.title} description={page.description} updated={page.updated} section="Connect" />
      <DocsHead eyebrow="Connect" title="Self-host" updated={page.updated}>{page.summary}</DocsHead>

      <SetupFacts
        items={[
          ["Licence", "MIT"],
          ["Runs on", "Your Cloudflare account (Workers Free works), plus an optional VPS"],
          ["Billing", "Off by default: calls are free and unmetered"],
          ["Support", "None promised. Issues and pull requests are welcome on GitHub"],
        ]}
      />

      <Step n={1} id="prerequisites" title="Prerequisites" purpose="Tools on the machine you deploy from.">
        <CodeBlock code={`# bun 1.4.4 and Rust stable with the wasm32 target\nrustup target add wasm32-unknown-unknown\ncargo install worker-build\ngit clone ${GITHUB_URL}\ncd fnchain && bun install`} />
      </Step>

      <Step n={2} id="cloudflare" title="Cloudflare resources" purpose="Create the databases, the key-value namespace and the buckets once, then note their ids.">
        <CodeBlock code={"bunx wrangler login\nbunx wrangler d1 create fnchain-core\nbunx wrangler kv namespace create fnchain-keys\nbunx wrangler r2 bucket create fnchain-raw\nbunx wrangler r2 bucket create fnchain-jobs"} />
      </Step>

      <Step n={3} id="config" title="The deploy config" purpose="One file holds your hosts, resource ids and settings. It is gitignored and never committed.">
        <CodeBlock code={"cp deploy/example.json deploy/local.json\n# replace every <placeholder> and YOUR_DOMAIN with your own\n# billing.enabled stays false: calls are free and unmetered"} />
      </Step>

      <Step n={4} id="deploy" title="Deploy" purpose="Builds, migrates D1, sets the platform secrets once and deploys every Worker and the web app.">
        <CodeBlock code={"export CLOUDFLARE_API_TOKEN=... CLOUDFLARE_ACCOUNT_ID=...\nbun scripts/deploy.ts\n# or another config: bun scripts/deploy.ts --config path/to/config.json"} />
        <p className="muted">Generated secrets are written to <span className="mono">.deploy/secrets.json</span> (gitignored). Keep a copy in a password manager.</p>
      </Step>

      <Step n={5} id="vps" title="Optional VPS engine host" purpose="APIs marked host vps in the catalog run their engines on a container host you run.">
        <p className="muted">Set <span className="mono">ENGINE_HOST_ORIGIN</span> on the chain and jobs Workers to your host. Without it, the Worker runs those APIs itself, and the image and document APIs can run past the 10 ms of CPU that Workers Free gives.</p>
      </Step>

      <Step n={6} id="local" title="Run it locally" purpose="The whole stack on your machine, with dev sign-in and no Cloudflare account.">
        <CodeBlock code={"bun scripts/dev.ts\n# stop it with: bun scripts/dev.ts stop"} />
      </Step>

      <p className="muted">
        The full guide, with secrets, custom domains and troubleshooting, is in the repository:{" "}
        <a href={SELF_HOST_URL} style={link} target="_blank" rel="noopener noreferrer">docs/self-host.md</a>.
      </p>
    </DocsShell>
  );
}
