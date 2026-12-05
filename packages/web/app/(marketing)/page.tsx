import Link from "next/link";
import { PlanCards } from "@/components/PlanCards";
import { apiCount, chainCount } from "@/lib/plan-copy";
import { currentSale } from "@/lib/sale";

export default async function HomePage() {
  const { sale } = await currentSale();
  const apis = apiCount();
  const chains = chainCount();
  return (
    <>
      <section className="wrap hero">
        <Link className="pill" href="/docs">
          <span className="dot-ok" />
          MCP server and CLI are available
        </Link>
        <h1 className="h1">Blockchain APIs for developers and agents</h1>
        <p className="lead">
          Decode, build, quote, verify and render on-chain data across EVM, Solana, TON, Sui and Bitcoin. Each API takes an input and returns an
          output. Your agent finds the right API and calls it, and you see every call and its cost.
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
              {"\n"}&gt; My Solana swap fails with &quot;transaction too large&quot;{"\n\n"}
              <span className="k">search_apis</span>
              {"  "}&quot;solana transaction too large&quot;{"\n"}
              <span className="k">call_api</span>
              {"     "}solana.tx.optimize
            </pre>
          </div>
          <div>
            <span className="eyebrow">Result</span>
            <div className="card demo-result">
              <div className="row" style={{ justifyContent: "space-between", gap: 12 }}>
                <span className="mono">solana.tx.optimize</span>
                <span className="pill">5 credits</span>
              </div>
              <p style={{ fontSize: 16, lineHeight: "26px" }}>1,404 → 1,118 bytes with 1 lookup table. Compute units 212,000. Fee 0.000041 SOL.</p>
              <p className="muted" style={{ fontSize: 14 }}>
                Unsigned transaction returned. You sign it with your own wallet.
              </p>
            </div>
            <div className="card stat3">
              <div>
                <div className="k">Spent today</div>
                <div className="num v">$1.12</div>
              </div>
              <div>
                <div className="k">Daily limit</div>
                <div className="num v">$5.00</div>
              </div>
              <div>
                <div className="k">Calls today</div>
                <div className="num v">6,210</div>
              </div>
            </div>
          </div>
        </div>
        <p className="muted" style={{ margin: "20px 0 0", textAlign: "center", fontSize: 14 }}>
          Works with Claude, Claude Code, ChatGPT, Codex, Grok Build, VS Code, Gemini CLI and any MCP client.
        </p>
      </section>

      <section id="product" className="band-alt">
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
              <p className="muted">It searches {apis} APIs in plain language, reads the schema and calls the one it needs.</p>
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
              {apis} APIs on {chains} chains
            </h3>
            <p className="muted">Transactions, decoding, pricing math, sign-in, rendering and more.</p>
          </div>
          <div>
            <h3 className="h3">Search in plain language</h3>
            <p className="muted">Agents load three tools, not {apis}, and find the right API by describing the task.</p>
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
            <h3 className="h3">Pay by card or USDC</h3>
            <p className="muted">Plans, top-ups, or pay per call with x402 without an account.</p>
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
                Every plan includes all APIs, the MCP server and the CLI. Credits are charged only when a call succeeds.
              </p>
            </div>
            <Link className="btn" href="/pricing">
              Compare plans
            </Link>
          </div>
          <PlanCards sale={sale} />
          <p className="muted" style={{ fontSize: 14, textAlign: "center" }}>
            No account? Agents can pay per call in USDC with x402.{" "}
            <Link href="/docs" style={{ textDecoration: "underline" }}>
              How x402 works
            </Link>
          </p>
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
