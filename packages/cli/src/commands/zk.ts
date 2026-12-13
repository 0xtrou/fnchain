// zk prove: proving runs in the CLI on the customer's machine with their own Circom, Noir or SP1
// toolchain, free (DEC-062, ADR-041). The runner is not released yet, so the command says so and
// exits instead of pretending. It makes no network call and runs nothing.
import type { App } from "../app";
import { command } from "../builder";
import { CliError, EXIT } from "../errors";

export const prove = command<App>("zk.prove", "1.0.0")
  .summary("Make a ZK proof on this machine, free. The local prover is not released yet.")
  .flag("circuit", "string", "Path to the circuit (Circom, Noir or SP1 project).")
  .flag("input", "string", "Path to the input file.")
  .handle(async () => {
    throw new CliError("ZK proving is not available in this version of the CLI.", {
      exit: EXIT.other,
      code: "cli.zk_prove_unavailable",
      fix: "It will run on your machine with your own Circom, Noir or SP1 toolchain, free, and is not hosted by Fnchain. Update the CLI when it ships.",
    });
  });

export default [prove];
