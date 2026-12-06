// completion bash | zsh | fish | powershell: a script generated from the registry, so it always
// matches the commands and flags of this version.
import type { App } from "../app";
import { type Command, GLOBAL_FLAGS, command } from "../builder";
import { usage } from "../errors";

export type Tree = Map<string, { words: Set<string>; flags: Set<string> }>;

/** For each command path prefix: the next words and the flags. "" is the root. */
export function tree(cmds: Command<App>[]): Tree {
  const t: Tree = new Map();
  const node = (k: string) => {
    if (!t.has(k)) t.set(k, { words: new Set(), flags: new Set(GLOBAL_FLAGS.map((f) => `--${f.name}`)) });
    return t.get(k)!;
  };
  for (const c of cmds) {
    for (let i = 0; i < c.path.length; i++) node(c.path.slice(0, i).join(" ")).words.add(c.path[i]!);
    const n = node(c.path.join(" "));
    for (const f of c.flags) n.flags.add(`--${f.name}`);
  }
  return t;
}

const list = (s: Set<string>) => [...s].sort().join(" ");

export function bash(t: Tree): string {
  const cases = [...t].map(([k, v]) => `    "${k}") opts="${list(v.words)} ${list(v.flags)}" ;;`).join("\n");
  return `# snapfzz completion for bash. Add to ~/.bashrc: eval "$(snapfzz completion bash)"
_snapfzz() {
  local cur path w opts
  cur="\${COMP_WORDS[COMP_CWORD]}"
  path=""
  for w in "\${COMP_WORDS[@]:1:COMP_CWORD-1}"; do
    case "$w" in -*) ;; *) if [ -z "$path" ]; then path="$w"; else path="$path $w"; fi ;; esac
  done
  case "$path" in
${cases}
    *) opts="" ;;
  esac
  COMPREPLY=( $(compgen -W "$opts" -- "$cur") )
}
complete -F _snapfzz snapfzz
`;
}

export function zsh(t: Tree): string {
  return `#compdef snapfzz
# snapfzz completion for zsh. Add to ~/.zshrc: eval "$(snapfzz completion zsh)"
autoload -U bashcompinit 2>/dev/null && bashcompinit
${bash(t)}`;
}

export function fish(t: Tree): string {
  const lines: string[] = ["# snapfzz completion for fish. Save as ~/.config/fish/completions/snapfzz.fish", "complete -c snapfzz -f"];
  for (const [k, v] of t) {
    const cond = k === "" ? "__fish_use_subcommand" : `__fish_seen_subcommand_from ${k.split(" ").at(-1)}`;
    for (const w of [...v.words].sort()) lines.push(`complete -c snapfzz -n '${cond}' -a ${w}`);
  }
  for (const f of GLOBAL_FLAGS) lines.push(`complete -c snapfzz -l ${f.name} -d '${f.describe.replace(/'/g, "")}'`);
  return `${lines.join("\n")}\n`;
}

export function powershell(t: Tree): string {
  const entries = [...t].map(([k, v]) => `  '${k}' = @(${[...v.words, ...v.flags].sort().map((w) => `'${w}'`).join(", ")})`).join("\n");
  return `# snapfzz completion for PowerShell. Add to $PROFILE: snapfzz completion powershell | Out-String | Invoke-Expression
$snapfzzTree = @{
${entries}
}
Register-ArgumentCompleter -Native -CommandName snapfzz -ScriptBlock {
  param($word, $ast, $cursor)
  $words = @($ast.CommandElements | Select-Object -Skip 1 | ForEach-Object { $_.ToString() } | Where-Object { $_ -notlike '-*' -and $_ -ne $word })
  $key = ($words -join ' ')
  $opts = $snapfzzTree[$key]
  if ($opts) { $opts | Where-Object { $_ -like "$word*" } | ForEach-Object { [System.Management.Automation.CompletionResult]::new($_, $_, 'ParameterValue', $_) } }
}
`;
}

export function completionCommand(all: () => Command<App>[]) {
  return command<App>("completion", "1.0.0")
    .summary("Print a shell completion script.")
    .arg("shell", "bash, zsh, fish or powershell.")
    .example('eval "$(snapfzz completion bash)"')
    .handle(async (p, app) => {
      const t = tree(all());
      const shells: Record<string, (t: Tree) => string> = { bash, zsh, fish, powershell };
      const make = shells[String(p.args.shell)];
      if (!make) throw usage("Shell must be bash, zsh, fish or powershell.");
      app.out(make(t).trimEnd());
    });
}
