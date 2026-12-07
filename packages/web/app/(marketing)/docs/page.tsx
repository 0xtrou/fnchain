import Link from "next/link";
import { DocsLd } from "@/components/docs/DocsLd";
import { docsFaq } from "@/lib/seo/faq";
import { faqPage } from "@/lib/seo/jsonld";
import { metaFor, seoPage } from "@/lib/seo/pages";
import { formatIsoDay } from "@/lib/pricing";
import { DocsShell } from "@/components/DocsShell";
import { InstallPrompt } from "@/components/InstallPrompt";

export const metadata = metaFor("/docs");

const ways = [
  { href: "/docs/mcp", title: "MCP", badge: null, best: "AI agents and chat apps", text: "Claude, Codex, ChatGPT, VS Code and other agents. Sign in once in the browser." },
  { href: "/docs/http", title: "HTTP", badge: null, best: "Backends, scripts and bots", text: "Call any API as a JSON endpoint with an API key, from any language." },
  { href: "/docs/mcpfs", title: "mcpfs", badge: "Developer preview", best: "Shell-based agents on Linux", text: "Mount Snapfzz as a read-only folder. API pages are files, tools are commands." },
  { href: "/docs/cli", title: "CLI", best: "Terminals and shell scripts", text: "Sign in, find and call APIs, and set up MCP in every agent at once." },
];

export default function DocsPage() {
  const page = seoPage("/docs");
  const faq = docsFaq();
  return (
    <DocsShell active="/docs" toc={[{ id: "quick", label: "Quick start" }, { id: "methods", label: "Choose a method" }, { id: "faq", label: "Questions" }]}>
      <DocsLd path="/docs" title={page.title} description={page.description} updated={page.updated} section="Get started" extra={[faqPage(faq)]} />
      <div className="stack" style={{ gap: 10 }}>
        <span className="faint" style={{ fontSize: 13 }}>Get started</span>
        <h1 className="docs-h1">Connect an agent</h1>
        <p className="lead" style={{ fontSize: 17 }}>{page.summary}</p>
        <p className="faint" style={{ fontSize: 13 }}>
          Updated <time dateTime={page.updated}>{formatIsoDay(page.updated)}</time>
        </p>
      </div>

      <h2 id="quick" className="docs-h2">Quick start</h2>
      <p className="muted">Paste this into your agent. It adds the MCP server, opens the sign-in and checks the connection.</p>
      <InstallPrompt />

      <h2 id="methods" className="docs-h2">Choose a method</h2>
      <p className="muted">All methods use the same APIs and credits. Pick the one that matches where your code runs.</p>
      <div className="way-grid m-1col">
        {ways.map((w) => (
          <Link key={w.href} href={w.href} className="way">
            <span className="way-title">
              {w.title}
              {w.badge && <span className={`badge${w.badge === "Developer preview" ? " info" : ""}`}>{w.badge}</span>}
            </span>
            <span style={{ fontSize: 13, fontWeight: 500 }}>Best for {w.best.toLowerCase()}</span>
            <span className="muted">{w.text}</span>
          </Link>
        ))}
      </div>

      <h2 id="faq" className="docs-h2">Questions</h2>
      <div className="faq stack" style={{ gap: 12 }}>
        {faq.map((q) => (
          <details key={q.question} className="card">
            <summary>{q.question}</summary>
            <p>{q.answer}</p>
          </details>
        ))}
      </div>
    </DocsShell>
  );
}
