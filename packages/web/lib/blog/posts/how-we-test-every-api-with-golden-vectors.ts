import { h2, json, p, table, ul } from "../build";
import type { Post } from "../types";
import { vectorApis, vectors, vec } from "../vectors";

export const post: Post = {
  slug: "how-we-test-every-api-with-golden-vectors",
  title: "How we test every API against golden vectors",
  description: "Every live Snapfzz API ships with golden vectors: known inputs with known outputs from specs. The release gate runs them, and the docs show the same ones.",
  summary:
    "A golden vector is an input paired with the exact output it must produce, with a note of where the expected value came from. Each API must have vectors, the release gate runs them, and the examples in the reference docs are the same vectors.",
  date: "2026-11-19",
  category: "Engineering",
  tags: ["testing", "correctness", "golden vectors"],
  related: ["functional-apis-not-data-products", "errors-your-agent-can-act-on"],
  sources: [
    { title: "EIP-155: simple replay attack protection", url: "https://eips.ethereum.org/EIPS/eip-155" },
    { title: "EIP-712: typed structured data hashing and signing", url: "https://eips.ethereum.org/EIPS/eip-712" },
    { title: "Solidity ABI specification", url: "https://docs.soliditylang.org/en/latest/abi-spec.html" },
    { title: "Uniswap v2 periphery: UniswapV2Library.sol", url: "https://github.com/Uniswap/v2-periphery/blob/master/contracts/libraries/UniswapV2Library.sol" },
    { title: "Snapfzz API reference", url: "/docs/api" },
  ],
  body: () => {
    const apis = vectorApis;
    const total = apis.reduce((n, a) => n + vectors(a).length, 0);
    const errors = apis.reduce((n, a) => n + vectors(a).filter((v) => v.error).length, 0);
    const rpc = apis.reduce((n, a) => n + vectors(a).filter((v) => v.rpc).length, 0);
    const mail = vec("evm.sig.verify", "eip712-mail-example");
    return [
      h2("What is a golden vector?"),
      p("A golden vector is a test case with a fixed input and the exact output the API must return. The word golden means the expected output is fixed first, from a trusted source, and the code has to match it. Nobody regenerates the expected value from the code under test."),
      p(`The ${apis.length} live APIs have ${total} vectors between them. ${total - errors} check a successful output and ${errors} check that a bad input fails with the right error code.`),
      h2("Where do the expected values come from?"),
      p("Each vector has a `source` field that says. The rule is that an expected value comes from a specification, a reference implementation or a hand calculation that is written down. Some examples from the live vectors:"),
      ul(
        "`evm.tx.decode`: the example transaction in EIP-155, with its signing key and sender from the specification.",
        "`evm.sig.verify`: the Ether Mail example from EIP-712, whose signing hash 0xbe609aee… is published in the specification.",
        "`evm.codec.rlp-ssz`: the examples from the Ethereum RLP documentation, such as `dog`, `[cat, dog]` and the integer 1024.",
        "`evm.amm.quote`: the Uniswap v2 `getAmountOut` and `getAmountIn` formulas, calculated by hand with integer arithmetic.",
        "`evm.tx.batch`: the selectors of Multicall3 and Safe MultiSend, written down from their interfaces.",
      ),
      p("Where no public example exists, for instance for signatures over a message, we sign with a public test account and check that the recovered signer is that account. The `source` field says so."),
      h2("What does a vector look like?"),
      p("This is the shape of a vector for `evm.codec.rlp-ssz`, from the repository:"),
      json(
        (({ name, input, output, source }) => ({ name, input, output, source }))(vec("evm.codec.rlp-ssz", "encode-integer-1024")),
        "evm.codec.rlp-ssz vector",
      ),
      p("A vector has `input`, then either `output` (compared as exact JSON) or `error` (the expected error code). It may also carry `rpc`, a list of recorded node answers, so an API that reads the chain can be tested without a network. " + `${rpc} vectors use recorded answers today, all for EIP-1271 checks.`),
      h2("When do the vectors run?"),
      p("Every API is built with the same engine, and the engine has one function, `verify_vectors`, that runs every vector of every API against the code. An API with no vectors fails that check. A test calls it for each domain, so a wrong digit fails the test suite."),
      p("The release gate also runs the suite before anything is merged into main. The gate runs locally from a git hook, and it does not depend on a hosted CI service. It checks, among other things, that the generated docs match the code."),
      h2("Why are the docs examples the same vectors?"),
      p("The examples in the reference documentation are generated from the same files. An example cannot drift from the behaviour because the build would fail first. If you copy a request from a docs page, you are copying a request the release gate has run."),
      p(`The same idea applies to schema changes. Inside a major version, a new minor release must stay backward compatible, and a check compares schemas against a lock file. Changes that break clients need a new major version. See [every major version is a product](/blog/every-major-version-of-an-api-is-a-product).`),
      h2("What do vectors not prove?"),
      ul(
        "They do not prove an API is right for inputs nobody wrote down. Math APIs also get property tests, for example that a swap quote never returns more than the pool invariant allows.",
        "They do not prove a node answers. Recorded node answers test our logic, not a provider's uptime.",
        "They are not a reason to skip your own checks. A decoder that matches the specification can still be given a transaction that is not the one you meant to inspect.",
      ),
      table(
        ["API", "Vectors", "Error vectors"],
        ...apis.map((a) => [a, String(vectors(a).length), String(vectors(a).filter((v) => v.error).length)]),
      ),
      p(`The EIP-712 vector above recovers the signer ${String((mail.output as { signer: string }).signer)} for the Ether Mail example. You can send the same request to the live API and expect the same answer.`),
    ];
  },
};
