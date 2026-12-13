// vanity: the same miners as `salt`, with one pattern flag and the method as a choice. It finds
// contract addresses only. It never makes, takes or prints a private key (ADR-006).
import type { App } from "../app";
import { command } from "../builder";
import { PATTERN_FLAGS, RUN_FLAGS, search, show } from "../miner/run";

export const vanity = (() => {
  const b = command<App>("vanity", "1.0.0")
    .summary("Find a vanity contract address (CREATE2 or CREATE3 salt). Runs on this machine, free; no private key is involved.")
    .flag("pattern", "string", "PREFIX, ...SUFFIX or PREFIX...SUFFIX in hex, like dead...beef.")
    .flag("method", "string", "Deployment method.", { values: ["create2", "create3"], default: "create3" })
    .flag("deployer", "string", "The factory address that deploys the contract.", { required: true })
    .flag("init-code-hash", "string", "create2 only: keccak256 of the init code (32 bytes of hex).")
    .flag("init-code", "string", "create2 only: the init code as hex, hashed here.");
  for (const [n, t, d, o] of [...PATTERN_FLAGS, ...RUN_FLAGS]) b.flag(n, t, d, o);
  return b
    .example("fnchain vanity --deployer 0x… --pattern c0ffee")
    .example("fnchain vanity --method create2 --deployer 0x… --init-code-hash 0x… --pattern 0000...ff --threads 4 --timeout 600")
    .handle(async (p, app) => {
      const kind = p.flags.method === "create2" ? "create2" : "create3";
      show(app, await search(p, app, { kind, deployer: p.flags.deployer as string, initCodeHash: p.flags["init-code-hash"] as string | undefined, initCode: p.flags["init-code"] as string | undefined, pattern: p.flags.pattern as string | undefined }));
      return undefined;
    });
})();

export default [vanity];
