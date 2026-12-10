# binance-rs: guide for coding agents

Unofficial, synchronous (blocking) Rust client for the Binance Spot API and the Binance
USDⓈ-M Futures API. Crate name `binance`, library root [src/lib.rs](src/lib.rs).

If you are *using* the crate rather than changing it, read [llm.txt](llm.txt) (short) or
[llm-full.txt](llm-full.txt) (every public method) instead.

## Commands

```sh
cargo build
cargo test                      # mock tests, no network, no keys
cargo test --test api_update_tests
cargo clippy --all-targets      # CI runs this on nightly; warnings are fine, errors are not
cargo fmt                       # CI checks formatting

# Live runs against Binance Demo Trading (real orders, simulated funds)
BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --example binance_demo_trading
BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --example binance_futures_tradfi
```

Minimum Rust is 1.89 (edition 2024). Never write API keys into the repository; the live
examples read `BINANCE_APIKEY` and `BINANCE_SECRET` from the environment.

## Layout

| Path | What it holds |
| --- | --- |
| [src/api.rs](src/api.rs) | `API` route enums (`Spot`, `Sapi`, `Futures`, `Papi`) mapped to URL paths, and the `Binance` trait that builds every client |
| [src/config.rs](src/config.rs) | `Config`: REST and websocket base URLs, `recv_window`, `key_type`, extra `headers`, `proxy`; `Config::default()`, `testnet()`, `demo()` |
| [src/client.rs](src/client.rs) | `Client`: blocking `reqwest` wrapper, signing through `Signer`, custom headers, error mapping. Private module |
| [src/signer.rs](src/signer.rs) | `Signer` and `KeyType`: HMAC-SHA256 (hex), RSA and Ed25519 (base64) request signing from PKCS#8 PEM keys |
| [src/util.rs](src/util.rs) | query string building, percent-encoding, `build_signed_request`, HMAC, client order ids |
| [src/errors.rs](src/errors.rs) | `error_chain` error type; `ErrorKind::BinanceError` carries Binance's `code` and `msg` |
| [src/general.rs](src/general.rs), [src/market.rs](src/market.rs), [src/account.rs](src/account.rs) | Spot: `General`, `Market`, `Account` |
| [src/model.rs](src/model.rs) | Spot request/response/event structs, and the `string_or_float` serde helpers |
| [src/websockets.rs](src/websockets.rs) | Spot streams and the WebSocket API user data stream |
| [src/savings.rs](src/savings.rs) | a few signed `/sapi` wallet endpoints |
| [src/futures/](src/futures/) | the same split for USDⓈ-M futures: `general`, `market`, `account`, `model`, `websockets`, `userstream` |
| [src/portfolio_margin/](src/portfolio_margin/) | Portfolio Margin (`papi.binance.com`): `account` (UM, CM and margin orders, funding) and `model` |
| [tests/](tests/) | `mockito` tests, bodies in [tests/mocks/](tests/mocks/) or inline |
| [examples/](examples/) | runnable examples; `binance_demo_trading` is the live end-to-end check |

## How a request flows

1. A client struct (`Market`, `Account`, `FuturesAccount`, ...) is built through the
   `Binance` trait: `Binance::new(api_key, secret)` or `Binance::new_with_config(.., &config)`.
   Each holds a `Client` (and `recv_window` for signed ones).
2. A method collects parameters in a `BTreeMap<String, String>`. The map keeps keys sorted,
   which fixes the order of the query string and therefore the signature payload. Tests
   match on that alphabetical order.
3. Public endpoints call `build_request(params)` then `client.get(API::..., Some(request))`.
   Signed endpoints call `build_signed_request(params, self.recv_window)?`, which adds
   `recvWindow` and `timestamp`, then `client.get_signed / post_signed / put_signed /
   delete_signed`, which appends `&signature=<hmac-sha256>` and sends the `X-MBX-APIKEY`
   header. All parameters travel in the query string, including for POST.
4. `Client::handler` deserializes a `200` body into the return type. A `400` becomes
   `ErrorKind::BinanceError(BinanceContentError { code, msg })`; other statuses become
   message errors.
5. GET requests are retried once when the connection drops before a response (Binance
   closes idle keep-alive connections). Requests that place or change orders are never
   retried.

## Adding an endpoint

1. Add a variant to `Spot` or `Futures` in [src/api.rs](src/api.rs) and its path in the
   `From<API> for String` match.
2. Add the response struct to the matching `model.rs`.
   - `#[serde(rename_all = "camelCase")]`.
   - Binance sends decimals as strings: use `#[serde(with = "string_or_float")]` for `f64`
     and `#[serde(default, with = "string_or_float_opt")]` for `Option<f64>`.
   - Make anything Binance may omit an `Option` (or `#[serde(default)]`). Binance adds
     fields often and unknown fields are ignored, so never use `deny_unknown_fields`.
   - Websocket events use single-letter keys: `#[serde(rename = "E")]` per field.
3. Add the method to the client struct, following its neighbours. Optional parameters are
   taken as `Into<Option<T>>` generics; larger requests get a request struct.
4. Add a `mockito` test. Signed requests always carry `recvWindow`, `timestamp` and
   `signature`, so match the query with `Matcher::Regex(..)` (alphabetical parameters,
   `timestamp=\\d+&signature=.*` at the end) and percent-encode JSON values.
5. If it can be exercised on Demo Trading, add a step to
   [examples/binance_demo_trading.rs](examples/binance_demo_trading.rs).
6. Update the README, [llm.txt](llm.txt) and [llm-full.txt](llm-full.txt).

## Things that are easy to get wrong

- **Futures conditional orders** (`STOP`, `STOP_MARKET`, `TAKE_PROFIT`,
  `TAKE_PROFIT_MARKET`, `TRAILING_STOP_MARKET`) live in the Algo service:
  `custom_algo_order` → `POST /fapi/v1/algoOrder`, with `triggerPrice`, `activatePrice` and
  `clientAlgoId`. `custom_order`, `custom_batch_orders` and `test_order` reject them locally.
- **TradFi perpetuals**: Binance spells the contract type `TRADIFI_PERPETUAL`. They use the
  normal futures endpoints; see the TradFi section of [llm-full.txt](llm-full.txt) for the
  leverage cap, price band, sessions and agreement.
- **Futures websocket routing**: a stream is only delivered on its own path, `/public`
  (book ticker, depth, RPI depth), `/market` (everything else public) or `/private` (user
  data). `FuturesStreamRoute::for_stream` picks it; a new stream name that is neither
  `x@y` nor `!x` needs a case there (as `tradingSession` has).
- **Websocket event dispatch**: events are matched by their `e` name first and only then by
  shape through an untagged enum. Events with the same shape as an existing one
  (`blockTrade` vs `trade`, `markPriceUpdate` vs `indexPriceUpdate`) must be added to the
  by-name match in `handle_msg`, or they are silently classified as the wrong variant.
- **Spot user data stream** goes through the WebSocket API
  (`userDataStream.subscribe.signature`); the `listenKey` REST endpoints were retired by
  Binance. The signature covers the sorted `key=value` params, including the compact JSON
  `filter`.
- **Spot `FillInfo.trade_id` is `i64`**: Smart Order Routing fills report `-1`.
- **Public structs are built with struct literals** by users (`OtoOrderListRequest { .. }`,
  `ModifyOrderRequest { .. }`), so adding a field to one is a breaking change. Prefer
  structs with a `new()` constructor or `Default` for new request types.
- **Two `FuturesMarket` types**: the REST client in `futures::market` and the websocket
  market enum in `futures::websockets`. Rename one on import when a file needs both.
- **Demo Trading differences**: no Smart Order Routing, no futures convert, no
  `pmAccountInfo`, history download ids come back `null`. Those are covered by mock tests
  only.

## Where the specifications are

- Spot: plain markdown at
  `https://raw.githubusercontent.com/binance/binance-spot-api-docs/master/` (`CHANGELOG.md`,
  `rest-api.md`, `web-socket-api.md`, `web-socket-streams.md`, `user-data-stream.md`).
- USDⓈ-M futures: the documentation site is rendered from specs that cannot be downloaded.
  The exact field names are in `binance/binance-connector-python`, under
  `clients/derivatives_trading_usds_futures` (`rest_api/api`, `rest_api/models`,
  `websocket_streams/models`), and its `CHANGELOG.md` lists what changed.
- When in doubt, call the demo exchange and look at the real response.
