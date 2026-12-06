// salt create2 | salt create3: mine a salt for a vanity contract address, on this machine. Free and
// local (ADR-040, ADR-041); the search needs no account, no network and no key.
import type { App } from "../app";
import { command } from "../builder";
import { PATTERN_FLAGS, RUN_FLAGS, search, show } from "../miner/run";

export const create2 = (() => {
  const b = command<App>("salt.create2", "1.0.0")
    .summary("Find a CREATE2 salt that gives a contract address with leading zeros or a pattern. Runs on this machine, free.")
    .flag("deployer", "string", "The address that calls CREATE2 (the factory).", { required: true })
    .flag("init-code-hash", "string", "keccak256 of the contract's init code (32 bytes of hex).")
    .flag("init-code", "string", "The init code as hex; hashed here, so use it instead of --init-code-hash.");
  for (const [n, t, d, o] of [...PATTERN_FLAGS, ...RUN_FLAGS]) b.flag(n, t, d, o);
  return b
    .example("snapfzz salt create2 --deployer 0x4e59b44847b379578588920cA78FbF26c0B4956C --init-code-hash 0x… --leading-zero-bytes 3")
    .example("snapfzz salt create2 --deployer 0x… --init-code-hash 0x… --prefix dead --json")
    .handle(async (p, app) => {
      show(app, await search(p, app, { kind: "create2", deployer: p.flags.deployer as string, initCodeHash: p.flags["init-code-hash"] as string | undefined, initCode: p.flags["init-code"] as string | undefined, pattern: undefined }));
      return undefined;
    });
})();

export const create3 = (() => {
  const b = command<App>("salt.create3", "1.0.0").summary("Find a CREATE3 salt: the same vanity address on every chain, whatever the contract's code. Runs on this machine, free.").flag("deployer", "string", "The address of the CREATE3 factory (the same on every chain).", { required: true });
  for (const [n, t, d, o] of [...PATTERN_FLAGS, ...RUN_FLAGS]) b.flag(n, t, d, o);
  return b
    .example("snapfzz salt create3 --deployer 0x… --prefix 000000")
    .handle(async (p, app) => {
      show(app, await search(p, app, { kind: "create3", deployer: p.flags.deployer as string, pattern: undefined }));
      return undefined;
    });
})();

export default [create2, create3];
