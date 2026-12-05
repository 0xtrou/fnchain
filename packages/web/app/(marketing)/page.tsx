import Link from "next/link";
import { ChainsSection } from "@/components/ChainsSection";
import { JsonLd } from "@/components/JsonLd";
import { PlanCards } from "@/components/PlanCards";
import { UptimeStrip } from "@/components/UptimeStrip";
import { catalogStats, countWord, joinNames } from "@/lib/catalog-stats";
import { formatNumber } from "@/lib/pricing";
import { callCredits, demoHeaders, errorCodeCount, fromPrice, isBeta, liveApisOnEveryPlan, MCP_TOOLS, testCredits } from "@/lib/home-copy";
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

// The demo result is a golden vector of evm.tx.decode, so the values are what the API returns.
const demo = vec("evm.tx.decode", "eip1559-erc20-transfer");
const demoTx = demo.output.transaction as { to: string; chain_id: string };
const demoCall = demo.output.call as { signature: string; args: { name: string; value: string }[] };

const pillars = [
  {
    title: "Decode any EVM transaction.",
    text: "Raw legacy, EIP-1559, EIP-4844 and EIP-7702 transactions become JSON: sender, fees and the decoded call. ERC-20 calls decode without an ABI.",
    ids: ["evm.tx.decode"],
  },
  {
    title: "Build calls you sign yourself.",
    text: "Encode calldata from JSON, or pack up to 256 calls into one Multicall3 or Safe multiSend transaction. You get unsigned data back.",
    ids: ["evm.calldata.encode", "evm.tx.batch"],
  },
  {
    title: "Verify signatures, smart accounts included.",
    text: "Recover the signer of EIP-191 and EIP-712 messages. Contract wallets are checked with EIP-1271 on the network you name.",
    ids: ["evm.sig.verify"],
  },
  {
    title: "Exact DeFi and contract math.",
    text: "Swap quotes for constant-product pools, liquidation prices for lending positions, storage slots and Uniswap v4 hook salts.",
    ids: ["evm.amm.quote", "evm.liquidation.price", "evm.storage.slot", "evm.uniswap-v4.hook-salt"],
  },
];

export default async function HomePage() {
  const { sale } = await currentSale();
  const stats = catalogStats();
  const faq = homeFaq();
  const liveNames = joinNames(stats.liveChains.map((c) => c.name));
  const headers = demoHeaders("evm.tx.decode");
  // A credit string ("0.001"), shown as is: no float math on credits (ADR-029).
  const decodeCredits = callCredits("evm.tx.decode");
  const demoTo = `${demoTx.to.slice(0, 6)}…${demoTx.to.slice(-4)}`;
  const toolWord = countWord(MCP_TOOLS.length);
  return (
    <>
      <JsonLd data={[organization(), webSite(), softwareApplication(), faqPage(faq)]} />
      <section className="wrap hero">
        <Link className="pill" href="/catalog">
          <span className="dot-ok" />
          Live: {stats.live} {liveNames} APIs and an MCP server
        </Link>
        <h1 className="h1">Blockchain transactions, decoded, built and verified in one call.</h1>
        <p className="lead">
          Snapfzz turns on-chain work into small APIs with one JSON input and one JSON output. Call them over HTTP, or connect your agent and let it find the
          right one. A failed call costs nothing.
        </p>
        <div className="cta-row">
          <Link className="btn dark" href="/signin">
            Start building
          </Link>
          <Link className="btn" href="/docs">
            Connect an agent
          </Link>
        </div>
      </section>

      <section className="wrap" style={{ paddingBottom: 96, display: "flex", flexDirection: "column", gap: 20 }}>
        <div className="proof">
          <div>
            <span className="num v">{stats.live}</span>
            <span className="k">live APIs, versioned</span>
          </div>
          <div>
            <span className="num v">Free</span>
            <span className="k">when a call fails</span>
          </div>
          <div>
            <span className="num v">{errorCodeCount()}</span>
            <span className="k">error codes, each with a fix</span>
          </div>
          <div>
            <span className="num v">{MCP_TOOLS.length}</span>
            <span className="k">MCP tools reach every API</span>
          </div>
        </div>
        <UptimeStrip />
      </section>

      <section id="product" className="band-line">
        <div className="wrap section">
          <div className="stack" style={{ gap: 12, maxWidth: 640 }}>
            <span className="eyebrow">Product</span>
            <h2 className="h2">Built for the on-chain work you repeat.</h2>
            <p className="lead" style={{ fontSize: 17 }}>
              Each API does one job, returns exact integers as strings, and ships with golden test vectors.
            </p>
          </div>
          <div className="pillars">
            {pillars.map((p) => (
              <div key={p.title} className="card pillar">
                <h3 className="h3">{p.title}</h3>
                <p className="muted">{p.text}</p>
                <div className="pillar-ids">
                  {p.ids.map((id) => (
                    <span key={id} className="row" style={{ gap: 6 }}>
                      <span className="mono faint">{id}</span>
                      {isBeta(id) && <span className="beta-tag">Beta</span>}
                    </span>
                  ))}
                </div>
              </div>
            ))}
          </div>
          <div>
            <Link className="btn" href="/catalog">
              Browse the catalog
            </Link>
          </div>
        </div>
      </section>

      <section id="how-it-works" className="band-line">
        <div className="wrap section">
          <div className="stack" style={{ gap: 12, maxWidth: 640 }}>
            <span className="eyebrow">How it works</span>
            <h2 className="h2">Your agent does the calling. You set the limits.</h2>
          </div>
          <div className="grid-auto">
            <div className="card step">
              <span className="mono faint">01</span>
              <h3 className="h3">Connect once.</h3>
              <p className="muted">Add one MCP URL to Claude, Codex, Gemini CLI or any client with remote MCP. Sign in and set a daily spend limit.</p>
            </div>
            <div className="card step">
              <span className="mono faint">02</span>
              <h3 className="h3">It finds the right API.</h3>
              <p className="muted">The agent describes the task, reads the schema and calls the API. {toolWord[0]!.toUpperCase() + toolWord.slice(1)} tools cover the whole catalog.</p>
            </div>
            <div className="card step">
              <span className="mono faint">03</span>
              <h3 className="h3">You see every call.</h3>
              <p className="muted">Each response reports the credits it used. When credits run low, the agent hands you a payment link.</p>
            </div>
          </div>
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
              {"\n"}&gt; What does this USDC transaction do? 0x02f8b0…{"\n\n"}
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
                <span className="pill">{decodeCredits} credits</span>
              </div>
              <p style={{ fontSize: 16, lineHeight: "26px" }}>
                EIP-1559 transaction on chain {demoTx.chain_id}. It calls {demoCall.signature.split("(")[0]}(
                {demoCall.args.map((a) => `${a.name} = ${a.value}`).join(", ").replace(/0x0+([0-9a-fA-F]{4})\b/, "0x…$1")}) on {demoTo}.
              </p>
              <p className="muted" style={{ fontSize: 14 }}>
                Decoded without an ABI. ERC-20 calls are recognized. Nothing is signed or sent.
              </p>
            </div>
            <div className="card resp-headers mono" aria-label="Response headers over HTTP">
              {headers.map(([k, v]) => (
                <div key={k}>
                  <span className="hk">{k}:</span>
                  <span>{v}</span>
                </div>
              ))}
            </div>
          </div>
        </div>
        <p className="muted" style={{ margin: "20px 0 0", textAlign: "center", fontSize: 14 }}>
          Works with Claude, Claude Code, ChatGPT, Codex, Grok Build, VS Code, Gemini CLI, Goose and other MCP clients.
        </p>
      </section>

      <ChainsSection />

      <section className="wrap section">
        <div className="sec-head">
          <div>
            <span className="eyebrow">Features</span>
            <h2 className="h2">Infrastructure you can build on.</h2>
          </div>
          <Link className="btn" href="/docs">
            Read the docs
          </Link>
        </div>
        <div className="features">
          <div>
            <h3 className="h3">No private keys, ever.</h3>
            <p className="muted">We never accept, store or log keys or seed phrases. APIs return unsigned transactions.</p>
          </div>
          <div>
            <h3 className="h3">Pay for results.</h3>
            <p className="muted">Credits leave your balance only when a call succeeds. Failed calls are free, whatever the cause.</p>
          </div>
          <div>
            <h3 className="h3">Errors your agent can act on.</h3>
            <p className="muted">{errorCodeCount()} stable codes, each with a fix and a short Markdown page. Codes are never renamed.</p>
          </div>
          <div>
            <h3 className="h3">Versions you can pin.</h3>
            <p className="muted">Send <span className="mono">Snapfzz-Version</span> to stay on a major. Minor and patch releases never break your input.</p>
          </div>
          <div>
            <h3 className="h3">A spend limit per agent.</h3>
            <p className="muted">Each connected agent gets its own daily limit. Change it or revoke access at any time.</p>
          </div>
          <div>
            <h3 className="h3">Feedback on every response.</h3>
            <p className="muted">Each response carries a one-time link. Your agent posts what went wrong and we read it.</p>
          </div>
        </div>
      </section>

      <section className="band-line">
        <div className="wrap section" style={{ gap: 40 }}>
          <div className="sec-head">
            <div>
              <span className="eyebrow">Pricing</span>
              <h2 className="h2">Three plans. Credits only for calls that work.</h2>
              <p className="lead" style={{ maxWidth: 560 }}>
                Plans start at {fromPrice()} a month.{liveApisOnEveryPlan() ? " Every live API is on every plan." : ""} Test keys are free and get{" "}
                {formatNumber(testCredits())} test credits a month.
              </p>
            </div>
            <Link className="btn" href="/pricing">
              Compare plans
            </Link>
          </div>
          <PlanCards sale={sale} showSla={false} />
        </div>
      </section>

      <section id="faq" className="wrap section" style={{ gap: 32 }}>
        <div className="stack" style={{ gap: 12 }}>
          <span className="eyebrow">Questions</span>
          <h2 className="h2">What teams ask first.</h2>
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
            <h2 className="h2">Connect your agent and make the first call.</h2>
            <p style={{ color: "#A3A3A3", fontSize: 16 }}>One URL for agents. One key for everything else.</p>
          </div>
          <div className="row" style={{ gap: 12, flexWrap: "wrap" }}>
            <Link className="btn" href="/docs" style={{ background: "#FFFFFF", color: "#0A0A0A", borderColor: "#FFFFFF" }}>
              Read the docs
            </Link>
            <Link className="btn brand" href="/signin">
              Start building
            </Link>
          </div>
        </div>
      </section>
    </>
  );
}
