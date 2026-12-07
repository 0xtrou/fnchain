// Help text, built from the registry. `snapfzz`, `snapfzz <group>` and `snapfzz <command> --help`.
import type { App } from "./app";
import { type Command, GLOBAL_FLAGS, type Registry, signature } from "./builder";
import { padEnd, type Paint } from "./tui/color";

const GROUPS: [string, string][] = [
  ["auth", "Sign in and see who you are"],
  ["search", ""],
  ["describe", ""],
  ["call", ""],
  ["keys", "API keys"],
  ["mcp", "Connected agents and apps"],
  ["usage", ""],
  ["logs", "Audit log of requests"],
  ["billing", "Plan, credits and payments"],
  ["perks", "Plan perks"],
  ["draws", "Monthly draws"],
  ["account", "Account and passkeys"],
  ["feedback", "Tickets from your agents"],
  ["approvals", "Requests waiting for your approval"],
  ["jobs", "Queued API calls"],
  ["jackpot", ""],
  ["salt", "Contract-address salts, free on this machine"],
  ["vanity", ""],
  ["zk", "Zero-knowledge proofs, free on this machine"],
  ["pricing", ""],
  ["status", ""],
  ["completion", ""],
];

export function overview(reg: Registry<App>, c: Paint): string {
  // A command added later is listed even before it gets a line in GROUPS.
  const listed = new Set(GROUPS.map(([w]) => w));
  const extra = [...new Set(reg.commands.map((x) => x.path[0]!))].filter((w) => !listed.has(w)).map((w): [string, string] => [w, ""]);
  const rows = [...GROUPS, ...extra].filter(([word]) => reg.commands.some((x) => x.path[0] === word)).map(([word, about]) => {
    const own = reg.commands.find((x) => x.id === word);
    const subs = reg.children([word]).map((x) => x.path.slice(1).join(" "));
    return { word, about: own?.summary ?? about, subs };
  });
  const w = Math.max(...rows.map((r) => r.word.length));
  return [
    `${c.bold("Usage")}  snapfzz <command> [flags]`,
    "",
    c.bold("Commands"),
    ...rows.map((r) => `  ${c.brand(padEnd(r.word, w))}  ${r.about}${r.subs.length ? c.muted(`  (${r.subs.join(", ")})`) : ""}`),
    "",
    c.bold("Flags for every command"),
    ...GLOBAL_FLAGS.map((f) => `  ${padEnd(`--${f.name}${f.short ? `, -${f.short}` : ""}`, 16)}${f.describe}`),
    "",
    c.bold("For agents and CI"),
    "  --json on any command prints JSON; errors print {\"error\": {code, message, fix}} on stdout.",
    "  Never prompts: without a terminal, approvals print a link and wait, or exit 6 with --no-wait.",
    "  SNAPFZZ_API_KEY   API key for call and jobs, no sign-in needed.",
    "  SNAPFZZ_TOKEN     CLI token for account commands where no keyring exists.",
    "  snapfzz auth login prints a one-time code to enter on any device; no browser needed here.",
    "  snapfzz mcp request <agent> prints the MCP setup for Claude Code, Codex, Cursor and others.",
    "",
    c.muted("Run snapfzz <command> --help for details. Exit codes: 0 ok, 2 bad input, 3 not signed in or not allowed, 4 out of credits, 5 rate limited, 6 approval needed or refused, 1 other."),
  ].join("\n");
}

export function group(reg: Registry<App>, word: string, c: Paint): string | null {
  const subs = reg.children([word]);
  if (subs.length === 0) return null;
  const w = Math.max(...subs.map((s) => signature(s).length));
  const legend = subs.some((s) => s.sensitivity === "approval") ? ["", c.muted(`${c.warn("●")} needs your approval on the website.`)] : [];
  return [`${c.bold("Usage")}  snapfzz ${word} <command>`, "", ...subs.map((s) => `  ${padEnd(signature(s), w)}  ${s.summary}${s.sensitivity === "approval" ? c.warn(" ●") : ""}`), ...legend].join("\n");
}

export function commandHelp(cmd: Command<App>, c: Paint, subs: Command<App>[] = []): string {
  const flags = cmd.flags.map((f) => {
    const name = `--${f.name}${f.short ? `, -${f.short}` : ""}${f.type === "boolean" ? "" : ` <${f.values ? f.values.join("|") : f.type === "number" ? "n" : "value"}>`}`;
    const def = f.default !== undefined && f.type !== "boolean" ? c.muted(` (default ${f.default})`) : "";
    return [name, `${f.describe}${def}`] as const;
  });
  const w = Math.max(0, ...flags.map(([n]) => n.length), ...cmd.args.map((a) => a.name.length + 2));
  return [
    `${c.bold("Usage")}  snapfzz ${signature(cmd)}`,
    "",
    cmd.summary,
    ...(cmd.sensitivity === "approval" ? ["", `${c.warn("●")} From the CLI this change needs your approval on the website. The command waits for it.`] : []),
    ...(cmd.args.length ? ["", c.bold("Arguments"), ...cmd.args.map((a) => `  ${padEnd(`<${a.name}>`, w)}  ${a.describe}`)] : []),
    ...(flags.length ? ["", c.bold("Flags"), ...flags.map(([n, d]) => `  ${padEnd(n, w)}  ${d}`)] : []),
    ...(cmd.examples.length ? ["", c.bold("Examples"), ...cmd.examples.map((e) => `  ${e}`)] : []),
    ...(subs.length ? ["", c.bold("Subcommands"), ...subs.map((s) => `  ${padEnd(signature(s), w)}  ${s.summary}`)] : []),
    "",
    c.muted(`Command ${cmd.id} ${cmd.version}`),
  ].join("\n");
}

/** Closest command word, for "did you mean". */
export function suggest(reg: Registry<App>, words: string[]): string | null {
  const all = reg.commands.map((x) => x.path.join(" "));
  const target = words.join(" ");
  let best: [string, number] | null = null;
  for (const cand of all) {
    const d = distance(cand.slice(0, target.length + 2), target);
    if (d <= 2 && (!best || d < best[1])) best = [cand, d];
  }
  return best?.[0] ?? null;
}

function distance(a: string, b: string): number {
  const dp = Array.from({ length: a.length + 1 }, (_, i) => [i, ...Array(b.length).fill(0)] as number[]);
  for (let j = 1; j <= b.length; j++) dp[0]![j] = j;
  for (let i = 1; i <= a.length; i++) for (let j = 1; j <= b.length; j++) dp[i]![j] = Math.min(dp[i - 1]![j]! + 1, dp[i]![j - 1]! + 1, dp[i - 1]![j - 1]! + (a[i - 1] === b[j - 1] ? 0 : 1));
  return dp[a.length]![b.length]!;
}
