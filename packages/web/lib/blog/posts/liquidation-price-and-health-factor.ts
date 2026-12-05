import { h2, json, p, ul } from "../build";
import type { Post } from "../types";
import { vec } from "../vectors";

const base = vec("evm.liquidation.price", "two-eth-against-usdc");
const noPrice = vec("evm.liquidation.price", "no-current-price");
const under = vec("evm.liquidation.price", "already-liquidatable");

export const post: Post = {
  slug: "liquidation-price-and-health-factor",
  title: "Liquidation price and health factor",
  description: "Compute the price at which a lending position becomes liquidatable, with its health factor, using the threshold model of Aave and Compound. A beta API.",
  summary:
    "evm.liquidation.price is a beta API. For one collateral and one debt, it returns the collateral price at which the health factor reaches 1, and with a current price also the health factor and the percentage drop that remains. It uses the liquidation threshold model of Aave, Compound and their forks.",
  date: "2026-11-27",
  category: "Guides",
  tags: ["evm.liquidation.price", "lending", "health factor", "beta"],
  related: ["quote-a-swap-constant-product", "what-a-call-costs"],
  sources: [
    { title: "Aave: health factor and liquidations", url: "https://aave.com/help/borrowing/liquidations" },
    { title: "Snapfzz API reference: evm.liquidation.price", url: "/docs/api/evm.liquidation.price" },
  ],
  body: [
    h2("What is a health factor?"),
    p("Lending protocols let you borrow against collateral. They keep a number that says how safe the position is. [Aave defines it](https://aave.com/help/borrowing/liquidations) as total collateral value times the weighted average liquidation threshold, divided by total borrow value. When it falls below 1, the position can be liquidated."),
    p("The liquidation threshold is set per collateral asset. It is the fraction of the collateral's value that counts against the debt. A threshold of 82.5% means 1,000 of collateral supports up to 825 of debt before liquidation."),
    h2("What does evm.liquidation.price do?"),
    p("You give it one collateral and one debt. It returns the price of the collateral, in units of the debt token, at which the health factor equals 1. That is the liquidation price. If you also give a `current_price`, it adds the health factor now and how far the price can still fall."),
    p("The formula is `liquidation price = debt / (collateral amount × threshold)`, with amounts in whole tokens. The API works in integers and decimals you pass in, so it does not use floats."),
    h2("What does an example look like?"),
    p("A position with 2 ETH of collateral and 3,000 USDC of debt, at a liquidation threshold of 8,250 basis points (82.5%), with ETH at 2,500 USDC. ETH has 18 decimals and USDC has 6, so the amounts are in the smallest unit:"),
    json(base.input, "POST /v1/evm/liquidation/price"),
    json(base.output, "Response"),
    p("Check it: 3,000 / (2 × 0.825) = 1,818.18 USDC per ETH. The health factor at 2,500 is 2,500 × 2 × 0.825 / 3,000 = 1.375. The drop to liquidation is (2,500 − 1,818.18) / 2,500 = 27.27%, returned as 2,727 basis points, rounded down."),
    h2("What if I do not know the current price?"),
    p("Leave `current_price` out. You get only the liquidation price:"),
    json({ request: noPrice.input, response: noPrice.output }),
    h2("What does a liquidatable position look like?"),
    p("With 1 ETH at an 80% threshold, 3,000 USDC of debt and ETH at 3,000, the health factor is below 1 and the drop is 0:"),
    json({ request: under.input, response: under.output }),
    p("The liquidation price, 3,750, is above the current price. The position is already past its limit."),
    h2("How are the fields defined?"),
    ul(
      "`liquidation_price`: debt tokens per whole collateral token, 18 decimals, at health factor 1.",
      "`health_factor`: collateral value × threshold / debt, with 4 decimals. Below 1 means liquidatable.",
      "`drop_to_liquidation_bps`: how far the price can fall before liquidation, in basis points of the current price, rounded down. It is 0 when the position is already liquidatable.",
      "`liquidation_threshold_bps`: 1 to 10,000. 8,250 means 82.5%.",
    ),
    h2("What does it not model?"),
    ul(
      "One collateral and one debt. A position with several assets has a weighted threshold, so you must combine them yourself.",
      "Reading the position. You pass the amounts and the threshold. It does not call a protocol or a price oracle.",
      "Liquidation mechanics, such as the share of debt a liquidator may repay or the bonus they get. Those differ by protocol and version.",
      "Interest. Debt grows over time, so recompute with the current debt.",
    ),
    p("The API is in beta, so its output format may still change inside major version 1. It returns `evm.invalid_position` for zero collateral or debt or a threshold out of range, and `evm.math_overflow` if a product does not fit in 256 bits. A failed call costs no credits."),
    h2("Which threshold should I use?"),
    p("Use the liquidation threshold of your collateral asset on your protocol and market. On Aave, governance sets it for each asset, and it can change, so read the current value from the protocol rather than from a table you saved earlier."),
    h2("How would an agent use it?"),
    p("It reads the position and the threshold from the protocol, calls this API with the current price, and compares `drop_to_liquidation_bps` with a margin the person chose. If the margin is small, it can tell the person to add collateral or repay. The arithmetic stays the same on every call, so the agent can run it often."),
  ],
};
