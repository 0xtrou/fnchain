import { catalogStats, joinNames } from "../../catalog-stats";
import { MCP_URL } from "../../site";
import { code, h2, json, ol, p, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const decode = vec("evm.tx.decode", "eip1559-erc20-transfer");

export const post: Post = {
  slug: "introducing-the-fnchain-mcp-server",
  title: "Introducing the Fnchain MCP server",
  description: "One URL gives an AI agent four tools to find and call Fnchain blockchain APIs. Sign-in, daily spend limits and free failed calls are built in.",
  summary:
    "The Fnchain MCP server exposes four tools that let an agent discover APIs, read their schemas and call them. The tool list stays the same size however many APIs exist. Calls go through the same gateway as the HTTP API, so keys, limits and billing behave identically.",
  date: "2026-12-05",
  category: "Product",
  tags: ["MCP", "agents", "launch"],
  related: ["connect-claude-code-codex-chatgpt-and-other-mcp-clients", "finding-the-right-api-from-a-sentence", "errors-your-agent-can-act-on"],
  sources: [
    { title: "Model Context Protocol specification", url: "https://modelcontextprotocol.io/specification/2025-11-25" },
    { title: "Model Context Protocol: authorization", url: "https://modelcontextprotocol.io/specification/2025-11-25/basic/authorization" },
    { title: "Seitrace MCP server", url: "https://github.com/Seitrace/seitrace-mcp" },
    { title: "Fnchain docs: connect an agent", url: "/docs" },
  ],
  body: () => {
    const s = catalogStats();
    return [
      h2("What is the Fnchain MCP server?"),
      p(`It is a server for the [Model Context Protocol](https://modelcontextprotocol.io/specification/2025-11-25) that lets an agent use Fnchain. You add one URL, \`${MCP_URL}\`, to Claude, Claude Code, ChatGPT, Codex or any other MCP client. The agent signs in once, then finds and calls the APIs it needs. Today that is ${s.live} APIs on ${joinNames(s.liveChains.map((c) => c.name))}.`),
      h2("Which tools does it have?"),
      p("Four, in the order an agent uses them. The design follows the Seitrace MCP server, which showed that a few fixed tools can cover any number of endpoints."),
      ol(
        "`list_resources`: start here. It lists resource groups such as `evm.tx`, and ranks them for a plain-language `query`.",
        "`list_resource_actions`: the actions of one resource, with their tier and credits.",
        "`get_resource_action_schema`: the input and output schema, a tested example, the credits and the error codes of one action.",
        "`invoke_resource_action`: call it with a `payload`.",
      ),
      p("A resource is the first two parts of an API id and the action is the last: `evm.tx.decode` is the action `decode` of the resource `evm.tx`. There is no second naming scheme."),
      h2("Why four tools and not one per API?"),
      p("One tool per API would put every schema into the agent's context before it does anything, and most clients load all tools up front. With four tools, the tool list is the same size at 10 APIs and at 1,000. The agent pays for a schema only when it asks for one. The cost is up to four round trips for a first call, and one after that."),
      h2("What does a call look like?"),
      p("An agent asked about a transaction would call `invoke_resource_action` like this. The input and output below are a golden vector of the decode API, so this is what the call returns:"),
      json({ resource: "evm.tx", action: "decode", payload: { tx: String(decode.input.tx).slice(0, 34) + "…" } }, "invoke_resource_action"),
      p(`The result carries the API's JSON as structured content and its one-line summary as text: “${String(decode.output.summary).slice(0, 118)}…”. The result also has a one-time feedback URL in its metadata, for reporting a wrong result about exactly this call.`),
      h2("How does an agent sign in?"),
      p("With OAuth, as the MCP authorization specification describes. The server answers an unauthenticated request with a 401 that points to its metadata. The client discovers the sign-in details, registers itself and sends you to a consent page. You see what the app can do and choose a daily spend limit for it. For machines without a browser, an API key works as a bearer token."),
      h2("How does it bill?"),
      p("Exactly like the HTTP API, because it uses it. Every `invoke_resource_action` goes to the gateway with the caller's own credentials, so metering, limits and error codes are the same. A failed call costs nothing. Calls made through MCP are recorded with the channel `mcp`, so usage can be split by how it arrived."),
      h2("What happens when a call fails?"),
      p("The tool result has `isError: true` and the error object as structured content: `code`, `fix`, `retryable`, a docs link and, when credits ran out, a `pay_url` for the person. See [errors your agent can act on](/blog/errors-your-agent-can-act-on)."),
      h2("Which protocol versions does it speak?"),
      ul("2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"),
      p("The server picks the newest one the client asks for."),
      h2("What is not here yet?"),
      ul(
        "No command-line tool. Clients add the server with their own commands.",
        "Only EVM APIs are live. The other chains are being added.",
        "No payment without an account. Credits come from a plan or a top-up.",
      ),
      code(`claude mcp add --transport http fnchain ${MCP_URL}`, { lang: "bash", title: "Try it" }),
      p("[Connect Claude Code, Codex, ChatGPT and other MCP clients](/blog/connect-claude-code-codex-chatgpt-and-other-mcp-clients) lists the commands for each."),
      h2("Does the agent hold my keys?"),
      p("No. The server never accepts a private key, a seed phrase or a mnemonic, and an API that builds a transaction returns it unsigned. The agent prepares the data and a person signs it with their own wallet. [Why every API returns unsigned transactions](/blog/why-every-api-returns-unsigned-transactions) explains the checks behind that."),
      p("The agent holds a token that can spend credits, and nothing that can move funds. That is why the daily spend limit is part of sign-in: it caps the one thing the agent can spend."),
    ];
  },
};
