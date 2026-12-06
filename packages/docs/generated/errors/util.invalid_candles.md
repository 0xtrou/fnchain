# `util.invalid_candles`

<!-- Generated from code by snapfzz-docs 0.1.1 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Candles are not valid.**

A chart needs 2 to 1,000 candles in time order. Each candle has a time in milliseconds, open, high, low and close as decimal strings or numbers, and an optional volume. High must be at least the open and close, and low at most the open and close.

## What to do

Send candles as Binance kline rows ([openTime, open, high, low, close, volume, ...]), CoinGecko OHLC rows ([time, open, high, low, close]) or objects { t, o, h, l, c, v }. Sort them oldest first.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | util |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "util.invalid_candles",
    "docs": "https://snapfzz.com/docs/errors/util.invalid_candles",
    "fix": "Send candles as Binance kline rows ([openTime, open, high, low, close, volume, ...]), CoinGecko OHLC rows ([time, open, high, low, close]) or objects { t, o, h, l, c, v }. Sort them oldest first.",
    "message": "Candles are not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
