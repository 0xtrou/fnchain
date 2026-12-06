import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { API_URL } from "@/lib/site";
import { CodeBlock, DocsHead, RefTable, SetupFacts, Step } from "@/components/docs/Setup";

export const metadata: Metadata = pageMetadata({
  title: "HTTP and curl",
  description: "Call any Snapfzz API as a plain JSON endpoint with an API key.",
  path: "/docs/http",
});

const keyEnv = `export SNAPFZZ_API_KEY="snapfzz_live_…"`;
const curl = `curl -s ${API_URL}/v1/evm/tx/decode \\
  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"tx":"0x02f8…"}'`;
const versioned = `curl -s ${API_URL}/v1/evm/tx/decode \\
  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\
  -H "Snapfzz-Version: 1" \\
  -H "Content-Type: application/json" \\
  -d '{"tx":"0x02f8…"}'`;
const flat = (s: string) => s.replace(/\\\n\s+/g, " ");

export default function HttpPage() {
  return (
    <DocsShell
      active="/docs/http"
      toc={[
        { id: "key", label: "1. Create a key" },
        { id: "call", label: "2. Make a call" },
        { id: "response", label: "3. Read the response" },
        { id: "version", label: "Pin a version" },
        { id: "errors", label: "Handle errors" },
      ]}
    >
      <DocsHead eyebrow="Connect" title="HTTP">
        Call any Snapfzz API from your own code. Every API is a JSON endpoint that takes a POST request with an API key.
      </DocsHead>

      <SetupFacts
        items={[
          ["Best for", "Backends, scripts and bots"],
          ["Auth", "API key as a bearer token"],
          ["Base URL", <span key="u" className="mono" style={{ fontSize: 13 }}>{API_URL}</span>],
          ["Format", "JSON in, JSON out"],
        ]}
      />

      <div className="dsteps">
        <Step n={1} id="key" title="Create an API key" purpose="The key identifies your account and pays for calls. Use a test key while you build: it has its own monthly grant.">
          <p className="muted">
            Create one under <Link href="/app/keys" style={{ textDecoration: "underline" }}>API keys</Link>, then keep it in an environment variable, not in your code.
          </p>
          <CodeBlock code={keyEnv} />
        </Step>

        <Step n={2} id="call" title="Make a call" purpose="Send the input as JSON to the route of the API. Routes and schemas are in the API reference.">
          <CodeBlock code={curl} copy={flat(curl)} />
        </Step>

        <Step n={3} id="response" title="Read the response" purpose="The body is the API's output. Headers tell you what the call cost and how to trace it.">
          <RefTable
            head={["Header", "What it is for"]}
            rows={[
              ["X-Request-Id", "Quote it when you contact support. It is in every log line."],
              ["X-Api-Version", "The API and full version that answered."],
              ["X-Credits-Used", "Credits this call used."],
              ["X-Credits-Remaining", "Credits left on your account."],
              ["X-Feedback-Url", "One-time link to report a problem with this response."],
            ]}
          />
        </Step>
      </div>

      <h2 id="version" className="docs-h2">Pin a version</h2>
      <p className="muted">Without a version header, the default version answers. Send the major version to keep the same behaviour when a new major comes out.</p>
      <CodeBlock code={versioned} copy={flat(versioned)} />

      <h2 id="errors" className="docs-h2">Handle errors</h2>
      <p className="muted">
        Errors return a JSON body with a <span className="mono">type</span> to branch on, a <span className="mono">code</span> for the exact reason and a fix. Failed calls use no credits. See{" "}
        <Link href="/docs/errors" style={{ textDecoration: "underline" }}>error codes</Link>.
      </p>
    </DocsShell>
  );
}
