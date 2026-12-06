// The mcpfs option (ADR-034): mount the Snapfzz MCP server as a read-only folder with
// OpenAI's mcpfs (Linux, FUSE). The key stays in $SNAPFZZ_API_KEY, the same placeholder
// the rest of the docs use; a real key is never printed.
import { MCP_URL } from "@/lib/site";

export const MCPFS_REPO = "https://github.com/openai/mcpfs";
/** Where the examples mount the server. */
export const MOUNT = "~/snapfzz";
/** A live API used in the examples; the test checks it is in the generated catalog. */
export const EXAMPLE_API = "evm.tx.decode";

export type McpfsStep = { label: string; cmd: string };

export function mcpfsSteps(mcpUrl: string = MCP_URL, mount: string = MOUNT, apiId: string = EXAMPLE_API): McpfsStep[] {
  return [
    { label: "Install from the current commit (needs Rust and OpenSSL headers)", cmd: `cargo install --locked --git ${MCPFS_REPO} mcpfs-fusefs` },
    { label: "Set your API key", cmd: `export MCPFS_BEARER_TOKEN="$SNAPFZZ_API_KEY"` },
    { label: "Make the folder", cmd: `mkdir -p ${mount}` },
    { label: "Mount (stays in the foreground)", cmd: `mcpfs-fusefs mount ${mcpUrl} ${mount}` },
    { label: "List the tools", cmd: `ls ${mount}/tools` },
    { label: "Read a tool's help", cmd: `${mount}/tools/get_resource_action_schema --help` },
    { label: "Find an API", cmd: `${mount}/tools/list_resources --pretty --query 'decode a transaction'` },
    { label: "Read an API page", cmd: `cat ${mount}/resources/snapfzz/api/${apiId}` },
    { label: "Read the skill", cmd: `cat ${mount}/skills/snapfzz/SKILL.md` },
    { label: "Unmount", cmd: `fusermount3 -u ${mount}` },
  ];
}
