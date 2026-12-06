// Every command of the CLI, registered once (ADR-036). Help, completion, the generated reference and
// commands.lock.json read this list.
import type { App } from "./app";
import { type Command, Registry } from "./builder";
import account from "./commands/account";
import auth from "./commands/auth";
import billing from "./commands/billing";
import { completionCommand } from "./commands/completion";
import discover from "./commands/discover";
import jackpot from "./commands/jackpot";
import jobs from "./commands/jobs";
import keys from "./commands/keys";
import mcp from "./commands/mcp";
import salt from "./commands/salt";
import usage from "./commands/usage";
import vanity from "./commands/vanity";
import zk from "./commands/zk";

export function registry(): Registry<App> {
  const reg = new Registry<App>();
  const all = [...auth, ...discover, ...jobs, ...keys, ...mcp, ...usage, ...billing, ...jackpot, ...account, ...salt, ...vanity, ...zk] as Command<App>[];
  reg.add(...all);
  reg.add(completionCommand(() => reg.commands));
  return reg;
}
