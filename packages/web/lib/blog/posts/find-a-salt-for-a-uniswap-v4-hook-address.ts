import { h2, json, p, pick, table, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const before = vec("evm.uniswap-v4.hook-salt", "before-swap");
const delta = vec("evm.uniswap-v4.hook-salt", "swap-with-return-delta");

// Hook permission bits from Hooks.sol, in the order the API lists them.
const FLAGS: [string, number][] = [
  ["beforeInitialize", 1 << 13],
  ["afterInitialize", 1 << 12],
  ["beforeAddLiquidity", 1 << 11],
  ["afterAddLiquidity", 1 << 10],
  ["beforeRemoveLiquidity", 1 << 9],
  ["afterRemoveLiquidity", 1 << 8],
  ["beforeSwap", 1 << 7],
  ["afterSwap", 1 << 6],
  ["beforeDonate", 1 << 5],
  ["afterDonate", 1 << 4],
  ["beforeSwapReturnDelta", 1 << 3],
  ["afterSwapReturnDelta", 1 << 2],
  ["afterAddLiquidityReturnDelta", 1 << 1],
  ["afterRemoveLiquidityReturnDelta", 1],
];
const hex = (n: number) => `0x${n.toString(16).padStart(4, "0")}`;
const odds = 1 / 16384;
const missPct = (tries: number) => ((1 - odds) ** tries * 100).toFixed(1);

export const post: Post = {
  slug: "find-a-salt-for-a-uniswap-v4-hook-address",
  title: "Find a CREATE2 salt for a Uniswap v4 hook address",
  description: "A Uniswap v4 hook must be deployed at an address whose low 14 bits match its permissions. Find the CREATE2 salt with evm.uniswap-v4.hook-salt.",
  summary:
    "In Uniswap v4, the permissions of a hook are the low 14 bits of its address, so the hook has to be deployed at a matching address. evm.uniswap-v4.hook-salt searches CREATE2 salts until the address has exactly the flags you list. Each try has a 1 in 16,384 chance.",
  date: "2026-11-28",
  category: "Guides",
  tags: ["evm.uniswap-v4.hook-salt", "Uniswap v4", "CREATE2", "hooks"],
  related: ["abi-encode-calldata", "the-evm-networks-snapfzz-supports"],
  sources: [
    { title: "Uniswap v4 docs: hooks", url: "https://developers.uniswap.org/docs/protocols/v4/concepts/hooks" },
    { title: "Uniswap v4-core: Hooks.sol", url: "https://github.com/Uniswap/v4-core/blob/main/src/libraries/Hooks.sol" },
    { title: "EIP-1014: skinny CREATE2", url: "https://eips.ethereum.org/EIPS/eip-1014" },
    { title: "EIP-3860: limit and meter initcode", url: "https://eips.ethereum.org/EIPS/eip-3860" },
    { title: "Snapfzz API reference: evm.uniswap-v4.hook-salt", url: "/docs/api/evm.uniswap-v4.hook-salt" },
  ],
  body: [
    h2("Why does a hook need a special address?"),
    p("A Uniswap v4 pool can have a hook, a contract that runs at set points: before and after a swap, before and after liquidity changes, and so on. The pool manager has to know which of those points the hook uses. It does not store a list. It reads the answer from the hook's address: the [Uniswap docs](https://developers.uniswap.org/docs/protocols/v4/concepts/hooks) say the permissions are encoded in the address, and the low bits encode exactly the permissions the hook implements."),
    p("So a hook that uses `beforeSwap` must live at an address whose low bits say so, and no others. You cannot choose an address, but you can choose where CREATE2 puts it."),
    h2("What are the bits?"),
    p("There are 14 flags, one per bit of the low 14 bits of the address, as defined in `Hooks.sol`:"),
    table(["Flag", "Bit value"], ...FLAGS.map(([n, b]) => [`\`${n}\``, `\`${hex(b)}\``])),
    p("The mask is `0x3fff`. The API requires the address to match the flags you list exactly. A hook with `beforeSwap` only has low bits `0x0080`."),
    p("A return-delta flag only works together with its base permission. `beforeSwapReturnDelta` needs `beforeSwap`, for example, and the API refuses the combination without it with `evm.invalid_hook_flags`."),
    h2("How does CREATE2 give me control?"),
    p("[EIP-1014](https://eips.ethereum.org/EIPS/eip-1014) defines the address that CREATE2 makes: the last 20 bytes of `keccak256(0xff ‖ deployer ‖ salt ‖ keccak256(init_code))`. The deployer and the init code are fixed. The salt is the free input. Change it and the address changes unpredictably, so you try salts until the low 14 bits match."),
    h2("How do I ask for a salt?"),
    p("Send the `deployer`, the account that executes CREATE2, which is a factory or a CREATE2 deployer proxy. Send the `flags` and either the `init_code_hash` or the `init_code`. The init code is the creation bytecode plus the constructor arguments, and an `init_code` is limited to 49,152 bytes, the EIP-3860 limit. Send `init_code_hash` for anything larger."),
    json(before.input, "POST /v1/evm/uniswap-v4/hook-salt"),
    json(before.output, "Response"),
    p("The response gives the `salt` as 32 bytes for the CREATE2 call and as a number, the resulting `address`, its `flag_bits` and how many tries it took. The init code hash in this test vector, `0x1111…`, is a stand-in value, so a real hook gets different salts."),
    p("Two flags:"),
    json({ request: pick(delta.input, ["flags"]), response: pick(delta.output, ["address", "flag_bits", "salt_number", "iterations"]) }),
    h2("How long does it take?"),
    p(`Each salt has a 1 in 16,384 chance of matching, because 14 bits must be exact. On average that is 16,384 tries, and the two examples above took ${before.output.iterations} and ${delta.output.iterations}. The default is 40,000 tries per call and the limit is 200,000. By the formula, the chance of missing in 40,000 tries is about ${missPct(40000)}%, and in 200,000 tries about ${(((1 - odds) ** 200000) * 100).toExponential(1)}%.`),
    p("A search that finds nothing is an error, `evm.salt_not_found`, and its message tells you the `start_salt` to continue from. Send it back with `start_salt` and the search carries on where it stopped. A failed call costs no credits."),
    h2("What does the tier mean for cost?"),
    p("The search is real computation, so this API is in the light tier, above the instant tier that most EVM APIs use. See [what a call costs](/blog/what-a-call-costs)."),
    h2("What should I check before deploying?"),
    ul(
      "Use the same deployer, init code and constructor arguments for the deployment. A change to any of them changes the address.",
      "Check the address before you send the transaction, for example by deploying in a test first.",
      "The flags tell the pool manager which callbacks to call. List the callbacks your hook implements, and no others.",
    ),
    p("The salt search does not sign or send anything. It only computes addresses."),
    h2("Why does the deployer change the answer?"),
    p("The deployer is one of the inputs to the CREATE2 address. The same init code deployed by a different factory lands at a different address, so a salt found for one deployer is useless for another. Use the account that will actually send the deployment."),
  ],
};
