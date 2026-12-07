import { catalogStats } from "../../catalog-stats";
import { code, h2, json, ol, p, table, ul } from "../build";
import type { Post } from "../types";

export const post: Post = {
  slug: "finding-the-right-api-from-a-sentence",
  title: "Finding the right API from a sentence",
  description: "How the Snapfzz MCP server ranks resources for a query: plain keyword scoring over ids, names and summaries, with no model in the loop. It also runs over HTTP.",
  summary:
    "list_resources accepts a query in plain words and ranks resources by keyword matches in API ids, names, summaries and descriptions. It is simple on purpose: no embeddings and no model call. The scoring rules are small enough to predict.",
  date: "2026-12-01",
  category: "Engineering",
  tags: ["MCP", "search", "agents"],
  related: ["introducing-the-snapfzz-mcp-server", "connect-claude-code-codex-chatgpt-and-other-mcp-clients", "errors-your-agent-can-act-on"],
  sources: [
    { title: "Model Context Protocol specification", url: "https://modelcontextprotocol.io/specification/2025-11-25" },
    { title: "Seitrace MCP server (the four-tool design we followed)", url: "https://github.com/Seitrace/seitrace-mcp" },
    { title: "Snapfzz API catalog", url: "/catalog" },
  ],
  body: () => {
    const s = catalogStats();
    return [
      h2("How does an agent find an API?"),
      p(`An agent does not get ${s.total} tool definitions. The MCP server has four tools, and the first one, \`list_resources\`, is the way in. Pass a \`query\` in plain words and it returns the resources that match, each with a \`matches\` list of up to ten matching actions (name, API id and summary). The scores are not part of the result. Pass \`chain\` to keep one chain.`),
      p("A resource is the part of an API id before the action: `evm.tx.decode` is the action `decode` of the resource `evm.tx`. The agent then calls `list_resource_actions`, `get_resource_action_schema` and finally `invoke_resource_action`."),
      h2("How is a query scored?"),
      p("The server lowercases the query, splits it on anything that is not a letter or digit, drops words of one character and removes duplicates. Then every action is scored against every word, and each word counts once, at its best match:"),
      table(
        ["The word is contained in", "Points"],
        ["The API id or the action name", "3"],
        ["The summary or the resource name", "2"],
        ["The description", "1"],
      ),
      p("An action's score is the sum over the words. A resource is ranked by its best action times ten, plus the number of its actions that matched at all. Ties are broken by resource name. Results are limited to 20, and the actions inside a resource are sorted best first."),
      p("Matching is by substring, not by whole word. `decode` matches the description “decodes canonical RLP”, because that text contains `decode`."),
      h2("What does that give for a real query?"),
      p("This is the scoring applied to the live catalog for the query “decode a transaction”. The word `a` is dropped, leaving `decode` and `transaction`:"),
      table(
        ["Resource", "Matching actions (score)", "Rank score"],
        ["`evm.tx`", "`decode` (5), `batch` (2)", "52"],
        ["`evm.codec`", "`rlp-ssz` (2)", "21"],
      ),
      p("`decode` scores 5: 3 because the word is in the id `evm.tx.decode`, and 2 because `transaction` is in the summary “Decode a raw transaction or calldata”. `batch` gets 2 for `transaction` in its summary. The agent sees `evm.tx` first and opens it."),
      p("A second query, “swap quote uniswap”, shows the limits of the method. `evm.amm` scores 61. So does `evm.uniswap-v4`, because its hook-salt API mentions Uniswap and swaps. The tie is real, and the agent resolves it by reading the summaries and then the schema:"),
      json({ query: "swap quote uniswap", chain: "evm" }, "Arguments to list_resources"),
      h2("Why no embeddings?"),
      p("It would be easy to put a vector search here. We did not, for three reasons."),
      ul(
        "Predictable. A person can read the rules above and know why a result is first. A ranking that changes with a model version is hard to debug.",
        "Cheap and fast. There is no model to call and nothing to host, and the data is compiled into the Worker.",
        "Good enough at this size. Today the live catalog has " + `${s.live} APIs in a handful of resources. An agent can read all of the matches.`,
      ),
      p("The cost is that the wording matters. A query in another language, or one that uses words the summaries do not contain, finds nothing."),
      h2("What happens when nothing matches?"),
      p("An empty list comes back. Without a `query`, `list_resources` returns every resource, with the number of actions in each, so an agent can browse. If you later ask for a resource name that does not exist, the error lists names that look close."),
      h2("Where does the data come from?"),
      p("From the same code that serves the APIs. The documentation generator writes a file with every live resource, action, schema, example and error code, and the MCP Worker compiles it in. Only live APIs are listed, so an agent never finds something it cannot call. The planned APIs in the [catalog](/catalog) stay out of MCP until they ship."),
      h2("What does the whole flow look like?"),
      ol(
        "`list_resources` with `query`: find the resource.",
        "`list_resource_actions` with the resource: see its actions, tiers and credits.",
        "`get_resource_action_schema`: read the input and output schemas and a tested example.",
        "`invoke_resource_action` with a `payload`: call it.",
      ),
      code(`list_resources            { "query": "decode a transaction" }\nlist_resource_actions     { "resource": "evm.tx" }\nget_resource_action_schema { "resource": "evm.tx", "action": "decode" }\ninvoke_resource_action    { "resource": "evm.tx", "action": "decode", "payload": { "tx": "0x02f8b0…" } }`, { lang: "text", title: "Four calls to a first result" }),
      p("After the first time an agent can skip straight to the last call."),
    ];
  },
};
