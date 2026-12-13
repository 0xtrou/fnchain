// The mcpfs option (ADR-034): mount the Fnchain MCP server as a read-only folder with
// OpenAI's mcpfs (Linux, FUSE). The key stays in $FNCHAIN_API_KEY, the same placeholder
// the rest of the docs use; a real key is never printed.
import { MCP_URL } from "@/lib/site";

export const MCPFS_REPO = "https://github.com/openai/mcpfs";
/** Pinned openai/mcpfs main commit (ADR-034: install from mcpfs's tested commit). */
export const MCPFS_REV = "48b359f59fb58b7d679594d42dadaa205fd2e62c";
/** Where the examples mount the server. */
export const MOUNT = "~/fnchain";
/** A live API used in the examples; the test checks it is in the generated catalog. */
export const EXAMPLE_API = "evm.tx.decode";

export type McpfsStep = { label: string; cmd: string };

export function mcpfsSteps(mcpUrl: string = MCP_URL, mount: string = MOUNT, apiId: string = EXAMPLE_API): McpfsStep[] {
  return [
    { label: "Install", cmd: `cargo install --locked --git ${MCPFS_REPO} --rev ${MCPFS_REV} mcpfs-fusefs` },
    { label: "Set your API key", cmd: `export MCPFS_BEARER_TOKEN="$FNCHAIN_API_KEY"` },
    { label: "Make the folder", cmd: `mkdir -p ${mount}` },
    { label: "Mount", cmd: `mcpfs-fusefs mount ${mcpUrl} ${mount}` },
    { label: "List the tools", cmd: `ls ${mount}/tools` },
    { label: "Read a tool's help", cmd: `${mount}/tools/get_resource_action_schema --help` },
    { label: "Find an API", cmd: `${mount}/tools/list_resources --pretty --query 'decode a transaction'` },
    { label: "Read an API page", cmd: `cat ${mount}/resources/fnchain/api/${apiId}` },
    { label: "Read the skill", cmd: `cat ${mount}/skills/fnchain/SKILL.md` },
    { label: "Unmount", cmd: `fusermount3 -u ${mount}` },
  ];
}

export type McpfsPhase = { id: string; title: string; purpose: string; steps: McpfsStep[] };

/** The same commands grouped by what they are for, one copyable block per phase. */
export function mcpfsPhases(steps: McpfsStep[] = mcpfsSteps()): McpfsPhase[] {
  const pick = (from: number, to: number) => steps.slice(from, to);
  return [
    { id: "install", title: "Install mcpfs", purpose: "Builds the mcpfs-fusefs command from source. Needs Rust, FUSE 3 and OpenSSL headers.", steps: pick(0, 1) },
    { id: "mount", title: "Mount Fnchain", purpose: "Signs in with your API key and mounts the server as a folder. The mount stays in the foreground, so use a second terminal for the next step.", steps: pick(1, 4) },
    { id: "explore", title: "Find and read APIs", purpose: "Tools are commands and API pages are files. Agents that work in a shell can use them without an MCP client.", steps: pick(4, 9) },
    { id: "unmount", title: "Unmount", purpose: "Stops the mount when you are done.", steps: pick(9, 10) },
  ];
}

/** A phase as one shell block, each command under a comment with its label. */
export function phaseScript(p: McpfsPhase): string {
  return p.steps.length === 1 ? p.steps[0]!.cmd : p.steps.map((s) => `# ${s.label}\n${s.cmd}`).join("\n\n");
}
