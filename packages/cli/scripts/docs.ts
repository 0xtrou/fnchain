// docs/reference.md: the command reference, generated from the registry (ADR-020, ADR-037).
//   bun scripts/docs.ts           write it
//   bun scripts/docs.ts --check   fail when it differs from the code
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { GLOBAL_FLAGS, type Command, type FlagSpec, signature } from "../src/builder";
import { registry } from "../src/registry";
import { VERSION } from "../src/version";

const file = join(import.meta.dir, "..", "docs", "reference.md");
const cell = (s: string) => s.replace(/\|/g, "\\|");
const flag = (f: FlagSpec) => {
  const name = `\`--${f.name}${f.type === "boolean" ? "" : ` <${f.type === "number" ? "n" : "value"}>`}\`${f.short ? `, \`-${f.short}\`` : ""}`;
  const extra = [f.values ? `One of ${f.values.map((v) => `\`${v}\``).join(", ")}.` : "", f.default !== undefined ? `Default \`${f.default}\`.` : "", f.required ? "Required." : ""].filter(Boolean).join(" ");
  return `| ${name} | ${cell(f.describe)}${extra ? ` ${extra}` : ""} |`;
};

function section(c: Command<never>): string {
  const own = c.flags.filter((f) => !["approval", "no-wait"].includes(f.name));
  const lines = [`### \`fnchain ${c.path.join(" ")}\``, "", `${c.summary}${c.sensitivity === "approval" && !/needs (an )?approval/i.test(c.summary) ? " Needs an approval on the website." : ""}`, "", `Usage: \`fnchain ${signature(c)}\``, ""];
  if (c.args.length) lines.push("| Argument | |", "|---|---|", ...c.args.map((a) => `| \`<${a.name}>\`${a.required ? "" : " (optional)"}${a.variadic ? " (one or more)" : ""} | ${cell(a.describe)} |`), "");
  if (own.length) lines.push("| Flag | |", "|---|---|", ...own.map(flag), "");
  if (c.sensitivity === "approval") lines.push("With `--no-wait` it prints the approval link and exits 6; run it again with `--approval <id>` once approved.", "");
  if (c.examples.length) lines.push("```bash", ...c.examples, "```", "");
  lines.push(`<sub>${c.id} · ${c.version}</sub>`, "");
  return lines.join("\n");
}

export function render(): string {
  const cmds = registry().commands as unknown as Command<never>[];
  const groups = [...new Set(cmds.map((c) => c.path[0]!))];
  return [
    `# fnchain CLI reference (${VERSION})`,
    "",
    "<!-- Generated from the command registry by packages/cli/scripts/docs.ts. Do not edit: run `bun run docs:build`. -->",
    "",
    "Install with `npm install -g @fnchain/cli`, then run `fnchain auth login`.",
    "",
    "## Commands",
    "",
    "| Command | What it does |",
    "|---|---|",
    ...cmds.map((c) => `| [\`${c.path.join(" ")}\`](#fnchain-${c.path.join("-")}) | ${cell(c.summary)} |`),
    "",
    "## Flags for every command",
    "",
    "| Flag | |",
    "|---|---|",
    ...GLOBAL_FLAGS.map(flag),
    "",
    "## Exit codes",
    "",
    "| Code | Meaning |",
    "|---|---|",
    "| 0 | Done. |",
    "| 1 | Something else failed (network, server, some `--batch` lines). |",
    "| 2 | Invalid input: unknown command or flag, bad JSON, missing argument. |",
    "| 3 | Not signed in, or not allowed. |",
    "| 4 | Not enough credits. |",
    "| 5 | Rate limited. |",
    "| 6 | Approval needed, denied, expired or cancelled. |",
    "",
    "## Environment",
    "",
    "| Variable | |",
    "|---|---|",
    "| `FNCHAIN_TOKEN` | A CLI access token to use instead of the credential store (CI). Never refreshed or saved. |",
    "| `FNCHAIN_API_KEY` | An API key for `fnchain call` and `fnchain jobs`; no sign-in or credential store needed (CI, containers). Otherwise they use your sign-in. |",
    "| `FNCHAIN_ENV=local` | Use the local development stack (also the default when no origin is set). |",
    "| `FNCHAIN_*_ORIGIN`, `FNCHAIN_MCP_URL` | Point the CLI at your deployment (https only; unset, the local stack). A warning is printed for hosts outside the site's domain. |",
    "| `FNCHAIN_NO_BROWSER` | Never open a browser; print links instead. |",
    "| `FNCHAIN_NO_CACHE` | Do not cache the public API list on disk. |",
    "| `NO_COLOR`, `FORCE_COLOR` | Turn colour off or on. |",
    "",
    ...groups.flatMap((g) => [`## ${g}`, "", ...cmds.filter((c) => c.path[0] === g).map(section)]),
  ].join("\n");
}

if (import.meta.main) {
  const text = render();
  if (process.argv[2] === "--check") {
    let old = "";
    try {
      old = readFileSync(file, "utf8");
    } catch {
      old = "";
    }
    if (old !== text) {
      console.error("packages/cli/docs/reference.md differs from the code: run bun run docs:build.");
      process.exit(1);
    }
    console.log("cli reference ok.");
  } else {
    writeFileSync(file, text);
    console.log("packages/cli/docs/reference.md written.");
  }
}
