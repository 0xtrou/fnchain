import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { CopyButton } from "@/components/CopyButton";
import { DocsShell } from "@/components/DocsShell";
import { API_URL } from "@/lib/site";

export const metadata: Metadata = pageMetadata({
  title: "HTTP and curl",
  description: "Call any Snapfzz API as a plain JSON endpoint with an API key.",
  path: "/docs/http",
});

const curl = `curl -s ${API_URL}/v1/evm/tx/decode \\
  -H "Authorization: Bearer $SNAPFZZ_API_KEY" \\
  -H "Content-Type: application/json" \\
  -d '{"tx":"0x02f8…"}'`;

export default function HttpPage() {
  return (
    <DocsShell active="/docs/http">
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Connect</span>
        <h1 className="docs-h1">HTTP and curl</h1>
        <p className="lead" style={{ fontSize: 17 }}>Every API is a plain JSON endpoint. Send your key as a bearer token.</p>
      </div>
      <h2 id="key" className="docs-h2">Get a key</h2>
      <p className="muted">
        Create a key under <Link href="/app/keys" style={{ textDecoration: "underline" }}>API keys</Link> and keep it in <span className="mono">SNAPFZZ_API_KEY</span>.
      </p>
      <h2 id="call" className="docs-h2">Make a call</h2>
      <div className="code-wrap">
        <pre className="code">{curl}</pre>
        <CopyButton text={curl.replace(/\\\n\s+/g, " ")} className="btn sm code-copy" />
      </div>
      <p className="muted">
        Responses carry <span className="mono">X-Request-Id</span>, <span className="mono">X-Credits-Used</span> and{" "}
        <span className="mono">X-Credits-Remaining</span>. Failed calls use no credits.
      </p>
      <p className="muted">
        Find routes in the <Link href="/docs/api" style={{ textDecoration: "underline" }}>API reference</Link>, the{" "}
        <Link href="/catalog" style={{ textDecoration: "underline" }}>catalog</Link> or <a href="/openapi.json" style={{ textDecoration: "underline" }}>openapi.json</a>.
      </p>
    </DocsShell>
  );
}
