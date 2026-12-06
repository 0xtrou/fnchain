//! Util domain error codes (ADR-020). Every client-visible error of the chain-agnostic
//! APIs is one of these or a platform code from `snapfzz_shared_core::codes`.

snapfzz_shared_core::errors! {
    /// Domain: util
    INVALID_CANDLES = "util.invalid_candles", InvalidInput, retryable: false, since: "0.1.0",
        title: "Candles are not valid",
        description: "A chart needs 2 to 1,000 candles in time order. Each candle has a time in milliseconds, open, high, low and close as decimal strings or numbers, and an optional volume. High must be at least the open and close, and low at most the open and close.",
        fix: "Send candles as Binance kline rows ([openTime, open, high, low, close, volume, ...]), CoinGecko OHLC rows ([time, open, high, low, close]) or objects { t, o, h, l, c, v }. Sort them oldest first.";
    INVALID_DECIMAL = "util.invalid_decimal", InvalidInput, retryable: false, since: "0.1.0",
        title: "Number is not a plain decimal",
        description: "Prices, amounts and PnL are decimal strings such as \"142.30\" or \"-12840.55\". Exponents, separators, hex and empty strings are rejected, and so are values with more than 18 decimals.",
        fix: "Send the number as a plain decimal string. The `field` property names the field.";
    INVALID_OPTION = "util.invalid_option", InvalidInput, retryable: false, since: "0.1.0",
        title: "A render option is out of range",
        description: "An option such as scale, width, height, an indicator period or a text length is outside its allowed range.",
        fix: "Use scale 1 or 2, a width of 480 to 2,000 and a height of 320 to 1,200, indicator periods of 2 to 500, and short text. The `field` property names the option.";
    INVALID_TRANSFERS = "util.invalid_transfers", InvalidInput, retryable: false, since: "0.1.0",
        title: "Transfers cannot be drawn",
        description: "A flow diagram needs 1 to 200 transfers between at most 60 addresses. Each transfer has a from, a to, a positive amount and an asset. When the transfers use more than one asset, every transfer needs a usd value so the bands can be compared.",
        fix: "Send fewer transfers, or merge small ones into one. Add `usd` to every transfer when you mix assets.";
    INVALID_DOCUMENT = "util.invalid_document", InvalidInput, retryable: false, since: "0.1.0",
        title: "Document data is not valid",
        description: "An invoice, statement or receipt has a missing or inconsistent field: no line items, a total that does not equal the sum of its lines, an unknown currency format or text that is too long.",
        fix: "Fix the field named in `field`. Amounts are decimal strings in the currency's own unit and totals are checked to the last digit.";
    RENDER_FAILED = "util.render_failed", Internal, retryable: false, since: "0.1.0",
        title: "Image could not be rendered",
        description: "The renderer rejected the image. This is a fault on our side and no credits are used.",
        fix: "Retry once. If it fails again, send the request id to support.";
}
