import type { Metadata } from "next";
import Link from "next/link";
import { pageMetadata } from "@/lib/seo/metadata";
import { DocsShell } from "@/components/DocsShell";
import { CodeBlock, DocsHead, RefTable, SetupFacts, Step } from "@/components/docs/Setup";

export const metadata: Metadata = pageMetadata({
  title: "CLI",
  description: "The Snapfzz command-line tool: find and call APIs, and manage keys, connected apps, usage, logs and billing from the terminal.",
  path: "/docs/cli",
  noindex: true,
});

const link = { textDecoration: "underline" } as const;

export default function CliPage() {
  return (
    <DocsShell
      active="/docs/cli"
      toc={[
        { id: "install", label: "Install and sign in" },
        { id: "call", label: "Find and call APIs" },
        { id: "approvals", label: "Changes need your approval" },
        { id: "scripts", label: "Scripts and streaming" },
        { id: "commands", label: "Commands" },
        { id: "exit-codes", label: "Exit codes" },
      ]}
    >
      <DocsHead eyebrow="Connect" title="CLI" badge={{ label: "Coming soon" }}>
        One command-line tool for the whole console: find and call APIs, and manage keys, connected apps, usage, logs and billing.
      </DocsHead>

      <SetupFacts
        items={[
          ["Package", "@snapfzz/cli, Node 20.3 or later"],
          ["Sign-in", "A one-time code you enter on the website, kept in your system's credential store"],
          ["Output", "Text, or JSON with --json"],
          ["Status", "Not published yet"],
        ]}
      />

      <Step n={1} id="install" title="Install and sign in" purpose="Sign in once per machine. You approve the CLI on the website, like any connected app.">
        <CodeBlock code={"npm install -g @snapfzz/cli\nsnapfzz auth login"} />
        <p className="muted">
          <code>snapfzz auth login</code> shows a one-time code. Enter it at <code>snapfzz.com/device</code> on any device where you are signed in, check that it
          matches, and allow it. Nothing listens on your machine, so it works over SSH and in containers. The sign-in is stored in macOS Keychain, Windows
          Credential Manager or the Secret Service on Linux (GNOME Keyring, KWallet), never in a file. In CI, set <code>SNAPFZZ_TOKEN</code> instead.
        </p>
      </Step>

      <Step n={2} id="call" title="Find and call APIs" purpose="Search the catalog, read an API's input and price, then call it.">
        <CodeBlock code={"snapfzz search decode transaction\nsnapfzz describe evm.amm.quote\nsnapfzz call evm.amm.quote --data '{\"model\":\"constant_product\",\"amount_in\":\"1000\",\"reserve_in\":\"10000\",\"reserve_out\":\"10000\"}'"} />
        <p className="muted">
          Calls use your sign-in, or an API key from <code>SNAPFZZ_API_KEY</code>. The request id and credits used go to stderr, so the output stays clean for pipes.
        </p>
      </Step>

      <Step n={3} id="approvals" title="Changes need your approval" purpose="The CLI can read everything. It cannot change keys, connected apps, passkeys or billing on its own.">
        <CodeBlock code={"snapfzz keys create 'prod bot' --mode live"} />
        <p className="muted">
          The CLI files a request and opens <Link href="/app/approvals" style={link}>Approvals</Link>. When you approve it on the website, the change goes through once,
          exactly as asked. In a script, add <code>--no-wait</code> to get the link and exit, then run the same command with <code>--approval &lt;id&gt;</code>.
        </p>
      </Step>

      <Step n={4} id="scripts" title="Scripts and streaming" purpose="Long results print as they arrive, one JSON object per line with --json.">
        <CodeBlock code={"snapfzz call evm.tx.decode --batch txs.ndjson --concurrency 8 > decoded.ndjson\nsnapfzz logs tail --status 5xx\nsnapfzz logs list --all --json | jq -c 'select(.status >= 400)'"} />
        <p className="muted">
          <code>--batch</code> reads one input per line and keeps a few calls in flight. It waits out rate limits and stops early only when no later line can succeed,
          for example when credits run out.
        </p>
      </Step>

      <h2 id="commands" className="docs-h2">Commands</h2>
      <RefTable
        head={["Command", "What it is for"]}
        rows={[
          ["snapfzz auth login | logout | status", "Sign in, sign out, see who is signed in and the plan."],
          ["snapfzz search | describe | call", "Find an API, see its input and price, call it."],
          ["snapfzz keys list | create | roll | revoke", "API keys. Changes need approval."],
          ["snapfzz mcp list | request | limit | remove", "Connected agents and apps. Changes need approval."],
          ["snapfzz usage | usage calls", "Calls and credits per day, per API and per key."],
          ["snapfzz logs list | tail | show", "Search and follow the audit log of requests."],
          ["snapfzz billing status | orders | invoices | quote | plan | topup | cancel", "Plan, credits and payments. Payments need approval."],
          ["snapfzz perks | draws", "Plan perks and monthly draws."],
          ["snapfzz account | feedback | approvals", "Account and passkeys, tickets from your agents, pending approvals."],
          ["snapfzz pricing | status | completion", "Public prices, service status, shell completion."],
        ]}
      />

      <h2 id="exit-codes" className="docs-h2">Exit codes</h2>
      <RefTable
        head={["Code", "Meaning"]}
        rows={[
          ["0", "Done."],
          ["2", "Invalid input: unknown command or flag, bad JSON, missing argument."],
          ["3", "Not signed in, or not allowed."],
          ["4", "Not enough credits."],
          ["5", "Rate limited."],
          ["6", "Approval needed, denied, expired or cancelled."],
          ["1", "Anything else, including some --batch lines failing."],
        ]}
      />
    </DocsShell>
  );
}
