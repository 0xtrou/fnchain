import { code, h2, json, p, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const small = vec("evm.amm.quote", "exact-in-small-pool");
const eth = vec("evm.amm.quote", "exact-in-eth-usdc");
const exactOut = vec("evm.amm.quote", "exact-out");
const stable = vec("evm.amm.quote", "custom-fee");

export const post: Post = {
  slug: "quote-a-swap-constant-product",
  title: "Quote a swap in a constant-product pool",
  description: "Exact integer swap math for Uniswap v2 style pools with evm.amm.quote: the formula, the rounding, price impact, and what the beta API does not cover.",
  summary:
    "evm.amm.quote is a beta API for constant-product pools (x * y = k), such as Uniswap v2 and its forks. You send the reserves and either the input or the output amount, and get the other side, the fee, the price impact and the reserves after the trade. Concentrated liquidity pools are not covered.",
  date: "2026-11-26",
  category: "Guides",
  tags: ["evm.amm.quote", "AMM", "Uniswap v2", "beta"],
  related: ["liquidation-price-and-health-factor", "abi-encode-calldata"],
  sources: [
    { title: "Uniswap v2 whitepaper", url: "https://uniswap.org/whitepaper.pdf" },
    { title: "Uniswap v2 periphery: UniswapV2Library.sol", url: "https://github.com/Uniswap/v2-periphery/blob/master/contracts/libraries/UniswapV2Library.sol" },
    { title: "Uniswap v3 whitepaper (not covered by this API)", url: "https://uniswap.org/whitepaper-v3.pdf" },
    { title: "Fnchain API reference: evm.amm.quote", url: "/docs/api/evm.amm.quote" },
  ],
  body: [
    h2("What does evm.amm.quote do?"),
    p("It calculates a swap against a pool that keeps the product of its two reserves constant. This is the model of Uniswap v2 and the many forks of it. You send the reserves in the smallest unit of each token, a fee, and either `amount_in` or `amount_out`. The API returns the other amount, the fee taken, the price impact and the reserves after the trade."),
    p("The API is in beta. That means its output format may still change inside major version 1 and it is not covered by the backward-compatibility lock that stable versions have."),
    h2("What is the formula?"),
    p("Take reserves `x` and `y`, an input `a` and a fee in basis points `f` (30 means 0.3%). The fee is taken from the input first, and the rest moves along the curve:"),
    code("amount_out = a * (10000 - f) * y / (x * 10000 + a * (10000 - f))\namount_in  = x * amount_out * 10000 / ((y - amount_out) * (10000 - f)) + 1", { lang: "text", title: "Both directions, integer division" }),
    p("At the default fee of 30 basis points this is the same as the Uniswap v2 `getAmountOut` with 997 and 1000, and `getAmountIn` with the added 1. The [whitepaper](https://uniswap.org/whitepaper.pdf) derives the invariant, and the periphery library has the integer version."),
    h2("Why does the rounding matter?"),
    p("The router rounds down what it pays out and rounds up what you pay in. A quote that rounds the other way is off by one unit, and with a tight slippage limit or a token with 18 decimals that can make a transaction revert. The API does the integer arithmetic with the router's rounding. There are no floats."),
    h2("What does a quote look like?"),
    p("A small pool with 10,000 of each token and 1,000 going in. The fee is the default, 30 basis points:"),
    json({ request: small.input, response: small.output }),
    p("Check it by hand: 1000 × 9970 × 10000 / (10000 × 10000 + 1000 × 9970) = 906. The price impact is 940 basis points, which is 9.4%. It includes the fee, which is 3 units here."),
    p("A more realistic pool: 5,000 ETH against 12,000,000 USDC, where USDC has 6 decimals and ETH has 18. The spot price is 2,400 USDC per ETH. Selling 1 ETH:"),
    json({ request: eth.input, response: eth.output }),
    p("You get 2392322970 units, which is 2,392.32297 USDC. The price impact is 32 basis points: 30 of them are the fee and the rest is the move along the curve."),
    h2("How do I ask for an exact output?"),
    p("Send `amount_out` instead. The response tells you how much you must pay in, rounded up:"),
    json({ request: exactOut.input, response: exactOut.output }),
    p("Send exactly one of `amount_in` and `amount_out`."),
    h2("Can I change the fee?"),
    p("Yes, with `fee_bps`. A stable pair pool might charge 5 basis points:"),
    json({ request: stable.input, response: stable.output }),
    h2("What does it not cover?"),
    ul(
      "Concentrated liquidity, as in Uniswap v3 and v4. Those pools quote against price ranges and ticks, and the [v3 whitepaper](https://uniswap.org/whitepaper-v3.pdf) defines the model. `model` is a field so other models can arrive later. Today the only value is `constant_product`.",
      "Stable-swap curves and weighted pools. They are different formulas.",
      "Reading the pool. You send the reserves, for example from `getReserves()` on a v2 pair. The API does not call a node and the quote is only as fresh as your reserves.",
      "Multi-hop routes, tokens that take a fee on transfer, and gas. It quotes one pool.",
    ),
    h2("Which errors can it return?"),
    ul(
      "`evm.invalid_pool_state`: a reserve is zero, or the fee is 10,000 basis points or more.",
      "`evm.insufficient_liquidity`: you asked for an output as large as or larger than the reserve.",
      "`evm.math_overflow`: a product does not fit in 256 bits.",
      "`evm.invalid_number`: an amount is not a valid integer.",
    ),
    p("A failed call is free. The call is in the instant tier."),
    h2("How do I turn a quote into a limit?"),
    p("Take `amount_out` from an exact-in quote and subtract the slippage you accept. With 50 basis points, the minimum output is `amount_out * (10000 - 50) / 10000`, rounded down. Pass that to the swap function as its minimum. The quote is only a snapshot of the reserves you sent, so a limit is what protects you if the pool moves before your transaction is included."),
  ],
};
