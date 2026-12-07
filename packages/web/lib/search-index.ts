// What docs search looks through (components/DocsSearch.tsx). Built at build time from the
// catalog, the generated OpenAPI document, the generated search documents and the error codes, so it
// follows the code.
import { catalog } from "@/lib/config";
import { errorDocs } from "@/lib/errors-docs";
import { chainName, groupName } from "@/lib/labels";
import { operationsOf } from "@/lib/openapi";
import { isLiveId } from "@/lib/catalog-stats";
import searchJson from "@snapfzz-api/docs/generated/search.json";

// The same extra words the API search uses (chain names such as ethereum or btc, what short id parts
// stand for, error codes), from the generated search documents (packages/docs/generated/search.json).
const extra = new Map((searchJson.docs as { id: string; fields: { tags: string; errors: string } }[]).map((d) => [d.id, `${d.fields.tags} ${d.fields.errors}`]));

export type SearchDoc = { id: string; section: string; title: string; href: string; summary: string; text: string };

const pages: Omit<SearchDoc, "id">[] = [
  { section: "Get started", title: "Connect an agent", href: "/docs", summary: "Choose MCP, HTTP, mcpfs or the CLI.", text: "overview install prompt agent connect server url" },
  { section: "Connect", title: "MCP", href: "/docs/mcp", summary: "Add the MCP server to Claude, Codex, ChatGPT, VS Code and other agents.", text: "mcp server url oauth sign in claude code codex gemini cursor grok vs code goose cline amp opencode droid tools list_resources list_resource_actions get_resource_action_schema invoke_resource_action api key header" },
  { section: "Connect", title: "HTTP and curl", href: "/docs/http", summary: "Call any API as a JSON endpoint with an API key.", text: "http curl bearer authorization api key X-Request-Id X-Credits-Used X-Credits-Remaining X-Api-Version X-Feedback-Url Snapfzz-Version version json endpoint" },
  { section: "Connect", title: "mcpfs", href: "/docs/mcpfs", summary: "Mount the MCP server as a read-only folder on Linux.", text: "mcpfs fuse mount folder linux openai MCPFS_BEARER_TOKEN skill resources" },
  { section: "Connect", title: "CLI", href: "/docs/cli", summary: "Command-line tool for APIs and the console, on npm as @snapfzz/cli.", text: "cli command line terminal npm snapfzz auth login search describe call batch keys mcp usage logs tail billing approvals json ndjson keychain" },
  { section: "API reference", title: "All APIs", href: "/docs/api", summary: "Every API by chain.", text: "api reference list chains evm solana ton sui bitcoin multi-chain" },
  ...(["evm", "solana", "ton", "sui", "bitcoin", "multi"] as const).map((c) => {
    const name = c === "multi" ? "Multi-chain" : chainName(c);
    return { section: "API reference", title: `${name} APIs`, href: `/docs/api/${c}`, summary: `${name} APIs by what they are used for.`, text: `${c} ${name} chain apis` };
  }),
  { section: "Resources", title: "Error codes", href: "/docs/errors", summary: "Every error code, its HTTP status and what to do.", text: "errors codes status retry type" },
];

type Schema = { properties?: Record<string, { description?: string }>; description?: string };

function schemaWords(schema: unknown): string {
  const s = schema as Schema | undefined;
  if (!s?.properties) return "";
  return Object.entries(s.properties).map(([k, v]) => `${k} ${v.description ?? ""}`).join(" ");
}

function apiDocs(): SearchDoc[] {
  return catalog.map((a) => {
    const ops = operationsOf(a.id);
    const words = ops.flatMap(([path, , op]) => {
      const body = (op.requestBody as { content?: Record<string, { schema?: unknown }> } | undefined)?.content?.["application/json"]?.schema;
      const out = (op.responses as Record<string, { content?: Record<string, { schema?: unknown }> }> | undefined)?.["200"]?.content?.["application/json"]?.schema;
      return [path, op.summary ?? "", op.description ?? "", schemaWords(body), schemaWords(out)];
    });
    return {
      id: `api:${a.id}`,
      section: `${chainName(a.chain)} API${isLiveId(a.id) ? "" : " · coming soon"}`,
      title: a.id,
      href: `/docs/api/${a.id}`,
      summary: a.name,
      text: [a.endpoint, a.io, groupName(a.group), chainName(a.chain), extra.get(a.id) ?? "", ...words].join(" "),
    };
  });
}

function errorSearchDocs(): SearchDoc[] {
  return errorDocs.map((e) => ({
    id: `error:${e.code}`,
    section: "Error code",
    title: e.code,
    href: `/docs/errors/${e.code}`,
    summary: e.title,
    text: `${e.type} ${e.status} ${e.description} ${e.fix}`,
  }));
}

export function searchDocs(): SearchDoc[] {
  return [...pages.map((p) => ({ ...p, id: `page:${p.href}` })), ...apiDocs(), ...errorSearchDocs()];
}
