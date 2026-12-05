import Link from "next/link";
import { ChainsSection } from "@/components/ChainsSection";
import { JsonLd } from "@/components/JsonLd";
import { PlanCards } from "@/components/PlanCards";
import { catalogStats, joinNames } from "@/lib/catalog-stats";
import { tierById } from "@/lib/config";
import { homeFaq } from "@/lib/home-faq";
import { currentSale } from "@/lib/sale";
import { faqPage, organization, softwareApplication, webSite } from "@/lib/seo/jsonld";
import { pageMetadata, SITE_DESCRIPTION } from "@/lib/seo/metadata";
import { vec } from "@/lib/blog/vectors";

export const metadata = pageMetadata({
  title: "Snapfzz: blockchain APIs for developers and agents",
  description: SITE_DESCRIPTION,
  path: "/",
  absoluteTitle: true,
});

// The demo result is a golden vector of evm.tx.decode, so the numbers are what the API returns.
const demo = vec("evm.tx.decode", "eip1559-erc20-transfer");
const demoTx = demo.output.transaction as { hash: string; nonce: string; gas_limit: string };
const demoCall = demo.output.call as { signature: string; args: { name: string; value: string }[] };

export default async function HomePage() {
  const { sale } = await currentSale();
  const stats = catalogStats();
  const faq = homeFaq();
  // A credit string ("0.001"), shown as is: no float math on credits (ADR-029).
  const instant = tierById("instant")?.credits ?? "0";
  return (
    <>
      <JsonLd data={[organization(), webSite(), softwareApplication(), faqPage(faq)]} />
      <section className="wrap hero">
        <Link className="pill" href="/docs">
          <span className="dot-ok" />
          MCP server is live
        </Link>
        <h1 className="h1">Blockchain APIs for developers and agents</h1>
        <p className="lead">
          {stats.live} ready-made APIs to decode, build, quote and verify on {joinNames(stats.liveChains.map((c) => c.name))}, and {stats.planned} more
          on the way. Your agent picks the right one on its own. You pay only for calls that work.
        </p>
        <div className="cta-row">
          <Link className="btn dark" href="/signin">
            Get started
          </Link>
          <Link className="btn" href="/docs">
            Connect an agent
          </Link>
        </div>
      </section>

      <section className="wrap" style={{ paddingBottom: 96 }}>
        <div className="card demo">
          <div>
            <span className="eyebrow">Your agent</span>
            <pre className="code">
              <span className="c"># Add the server once</span>
              {"\n"}claude mcp add --transport http snapfzz \{"\n"}  https://mcp.snapfzz.com/mcp{"\n\n"}
              <span className="c"># Then ask in plain language</span>
              {"\n"}&gt; What does this Ethereum transaction do? 0x02f8b0…{"\n\n"}
              <span className="k">list_resources</span>
              {"            "}query &quot;decode a transaction&quot;{"\n"}
              <span className="k">invoke_resource_action</span>
              {"   "}evm.tx decode
            </pre>
          </div>
          <div>
            <span className="eyebrow">Result</span>
            <div className="card demo-result">
              <div className="row" style={{ justifyContent: "space-between", gap: 12 }}>
                <span className="mono">evm.tx.decode</span>
                <span className="pill">{instant} credits</span>
              </div>
              <p style={{ fontSize: 16, lineHeight: "26px" }}>
                EIP-1559 transaction on chain 1. It calls {demoCall.signature}: {demoCall.args.map((a) => `${a.name} = ${a.value}`).join(", ").replace(/0x0+([0-9a-fA-F]{4})\b/, "0x…$1")}.
              </p>
              <p className="muted" style={{ fontSize: 14 }}>
                Hash {demoTx.hash.slice(0, 10)}…{demoTx.hash.slice(-6)}, nonce {demoTx.nonce}, gas limit {demoTx.gas_limit}. Nothing is signed or sent.
              </p>
            </div>
            <div className="card stat3">
              <div>
                <div className="k">Live APIs</div>
                <div className="num v">{stats.live}</div>
              </div>
              <div>
                <div className="k">Live chains</div>
                <div className="num v">{stats.liveChains.length}</div>
              </div>
              <div>
                <div className="k">Failed calls</div>
                <div className="num v">Free</div>
              </div>
            </div>
          </div>
        </div>
        <p className="muted" style={{ margin: "20px 0 0", textAlign: "center", fontSize: 14 }}>
          Works with Claude, Claude Code, ChatGPT, Codex, Grok Build, VS Code, Gemini CLI and any MCP client.
        </p>
      </section>

      <ChainsSection />

      <section id="product" className="band-line">
        <div className="wrap section">
          <div className="stack" style={{ gap: 12, maxWidth: 640 }}>
            <span className="eyebrow">How it works</span>
            <h2 className="h2">Agents call the APIs. You set the limits.</h2>
          </div>
          <div className="grid-auto">
            <div className="card step">
              <span className="mono faint">01</span>
              <h3 className="h3">Connect</h3>
              <p className="muted">Add one URL to Claude, ChatGPT, Codex or any MCP client. Sign in once and set a daily spend limit.</p>
            </div>
            <div className="card step">
              <span className="mono faint">02</span>
              <h3 className="h3">Your agent calls APIs</h3>
              <p className="muted">It lists what is available, reads the schema and calls the one it needs.</p>
            </div>
            <div className="card step">
              <span className="mono faint">03</span>
              <h3 className="h3">You watch and pay</h3>
              <p className="muted">See every call and what it cost. When credits run low, your agent sends you a payment link.</p>
            </div>
          </div>
        </div>
      </section>

      <section className="wrap section">
        <div className="sec-head">
          <div>
            <span className="eyebrow">Features</span>
            <h2 className="h2">Blockchain infrastructure for agents and developers</h2>
          </div>
          <Link className="btn" href="/docs">
            Read the docs
          </Link>
        </div>
        <div className="features">
          <div>
            <h3 className="h3">
              {stats.live} APIs live, {stats.planned} planned
            </h3>
            <p className="muted">Decoding, encoding, pricing math, signatures and transaction building on {joinNames(stats.liveChains.map((c) => c.name))} today.</p>
          </div>
          <div>
            <h3 className="h3">Four tools, any number of APIs</h3>
            <p className="muted">The MCP server has four tools. Agents find the right API by describing the task, then read its schema.</p>
          </div>
          <div>
            <h3 className="h3">No private keys</h3>
            <p className="muted">We never accept, store or log private keys. APIs return unsigned transactions that you sign.</p>
          </div>
          <div>
            <h3 className="h3">Errors agents can act on</h3>
            <p className="muted">Every error says what to fix and links to a short page in Markdown.</p>
          </div>
          <div>
            <h3 className="h3">Spend limits per agent</h3>
            <p className="muted">Each agent gets its own access and a daily limit you can change or revoke.</p>
          </div>
          <div>
            <h3 className="h3">Pay by card</h3>
            <p className="muted">Plans and top-ups through a card checkout. Your agent can send you a payment link when credits run low.</p>
          </div>
        </div>
      </section>

      <section className="band-line">
        <div className="wrap section" style={{ gap: 40 }}>
          <div className="sec-head">
            <div>
              <span className="eyebrow">Pricing</span>
              <h2 className="h2">Three plans</h2>
              <p className="lead" style={{ maxWidth: 560 }}>
                Every plan includes the MCP server and the live APIs. Credits are charged only when a call succeeds.
              </p>
            </div>
            <Link className="btn" href="/pricing">
              Compare plans
            </Link>
          </div>
          <PlanCards sale={sale} />
        </div>
      </section>

      <section id="faq" className="wrap section" style={{ gap: 32 }}>
        <div className="stack" style={{ gap: 12 }}>
          <span className="eyebrow">Questions</span>
          <h2 className="h2">Common questions</h2>
        </div>
        <div className="faq">
          {faq.map((q) => (
            <details key={q.question}>
              <summary>{q.question}</summary>
              <p>{q.answer}</p>
            </details>
          ))}
        </div>
      </section>

      <section className="wrap" style={{ paddingBottom: 96 }}>
        <div className="cta-band m-pad">
          <div className="stack" style={{ gap: 8 }}>
            <h2 className="h2">Connect your first agent</h2>
            <p style={{ color: "#A3A3A3", fontSize: 16 }}>One URL. Works in the apps you already use.</p>
          </div>
          <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
            <Link className="btn" href="/docs" style={{ background: "#FFFFFF", color: "#0A0A0A", borderColor: "#FFFFFF" }}>
              Read the guide
            </Link>
            <Link className="btn brand" href="/signin">
              Get started
            </Link>
          </div>
        </div>
      </section>
    </>
  );
}
