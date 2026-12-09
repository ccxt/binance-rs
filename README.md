# binance-rs

Unofficial Rust Library for the [Binance Spot API](https://developers.binance.com/docs/binance-spot-api-docs) and the [Binance USDⓈ-M Futures API](https://developers.binance.com/docs/derivatives/usds-margined-futures/general-info).

Endpoints and models track the official changelogs as of December 2026, including:

- Spot: order lists (OCO/OTO/OTOCO/OPO/OPOCO), Smart Order Routing orders, execution rules, reference prices, block trades, `quoteNotionalLimit`, user data stream filters, cancel-replace, amend-keep-priority, commission rates, `myFilters`, order rate limits, trading-day and rolling-window tickers, `uiKlines`, and the WebSocket API user data stream that replaced the retired `listenKey` endpoints.
- Futures: conditional orders through the Algo service (`/fapi/v1/algoOrder`), batch place/cancel, modify order, V3 account/balance/position endpoints, symbol and account config, leverage brackets, commission rate, funding rate history, long/short ratios, basis, insurance fund, routed `/public`, `/market` and `/private` websocket streams, the `ALGO_UPDATE` / `TRADE_LITE` events, TradFi perpetuals (stocks, commodities, FX) with their trading schedule, batch modify, test orders, convert, history downloads, and the contract info, asset index, composite index and trading session streams.
- [Demo Trading](#demo-trading) for both, through `Config::demo()`.

Working with an AI coding assistant? See [llm.txt](./llm.txt) (short) and [llm-full.txt](./llm-full.txt) (complete reference).

[![Crates.io](https://img.shields.io/crates/v/binance.svg)](https://crates.io/crates/binance)
[![Build Status](https://travis-ci.org/wisespace-io/binance-rs.png?branch=master)](https://travis-ci.org/wisespace-io/binance-rs)
[![CI](https://github.com/wisespace-io/binance-rs/workflows/Rust/badge.svg)](https://github.com/wisespace-io/binance-rs/actions?query=workflow%3ARust)
[![MIT licensed](https://img.shields.io/badge/License-MIT-blue.svg)](./LICENSE-MIT)
[![Apache-2.0 licensed](https://img.shields.io/badge/License-Apache%202.0-blue.svg)](./LICENSE-APACHE)

[Documentation on docs.rs](https://docs.rs/crate/binance/)

## Binance API Telegram

  <https://t.me/binance_api_english>

## Usage

Add this to your Cargo.toml

```toml
[dependencies]
binance = { git = "https://github.com/ccxt/binance-rs.git" }
```

## Rust >= 1.89.0

```rust
rustup install stable
```

### Table of Contents  
- [MARKET DATA](#market-data)
- [ACCOUNT DATA](#account-data)
- [ERROR HANDLING](#error-handling)
- [TESTNET AND API CLUSTERS](#testnet-and-api-clusters)
- [DEMO TRADING](#demo-trading)
- [ORDER LISTS AND SMART ORDER ROUTING](#order-lists-and-smart-order-routing)
- [FUTURES](#futures)
- [TRADFI PERPETUALS](#tradfi-perpetuals)
- [USER STREAM CONFIGURATION](#user-stream-configuration)
- [WEBSOCKETS](#websockets)
  - [USER STREAM](#user-stream)
  - [TRADES](#trades)
  - [KLINE](#kline)
  - [MULTIPLE STREAMS](#multiple-streams)

### MARKET DATA

```rust
use binance::api::*;
use binance::model::*;
use binance::market::*;

fn main() {
    let market: Market = Binance::new(None, None);

    // Order book at default depth
    match market.get_depth("BNBETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {}", e),
    }

    // Order book at depth 500
    match market.get_custom_depth("BNBETH", 500) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {}", e),
    }

    // Latest price for ALL symbols
    match market.get_all_prices() {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    // Latest price for ONE symbol
    match market.get_price("BNBETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    // Current average price for ONE symbol
    match market.get_average_price("BNBETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    // Best price/qty on the order book for ALL symbols
    match market.get_all_book_tickers() {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    // Best price/qty on the order book for ONE symbol
    match market.get_book_ticker("BNBETH") {
        Ok(answer) => println!(
            "Bid Price: {}, Ask Price: {}",
            answer.bid_price, answer.ask_price
        ),
        Err(e) => println!("Error: {:?}", e),
    }

    // 24hr ticker price change statistics
    match market.get_24h_price_stats("BNBETH") {
        Ok(answer) => println!(
            "Open Price: {}, Higher Price: {}, Lower Price: {:?}",
            answer.open_price, answer.high_price, answer.low_price
        ),
        Err(e) => println!("Error: {:?}", e),
    }

    // last 10 5min klines (candlesticks) for a symbol:
    match market.get_klines("BNBETH", "5m", 10, None, None) {
        Ok(klines) => {   
            match klines {
                binance::model::KlineSummaries::AllKlineSummaries(klines) => {
                    let kline: KlineSummary = klines[0].clone(); // You need to iterate over the klines
                    println!(
                        "Open: {}, High: {}, Low: {}",
                        kline.open, kline.high, kline.low
                    )
                }
            }
        },
        Err(e) => println!("Error: {}", e),
    }
}
```

### ACCOUNT DATA

```rust
use binance::api::*;
use binance::account::*;

fn main() {
    let api_key = Some("YOUR_API_KEY".into());
    let secret_key = Some("YOUR_SECRET_KEY".into());

    let account: Account = Binance::new(api_key, secret_key);

    match account.get_account() {
        Ok(answer) => println!("{:?}", answer.balances),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.get_open_orders("WTCETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.limit_buy("WTCETH", 10, 0.014000) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.market_buy("WTCETH", 5) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.limit_sell("WTCETH", 10, 0.035000) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.market_sell("WTCETH", 5) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.custom_order("WTCETH", 9999, 0.0123, "SELL", "LIMIT", "IOC") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    let order_id = 1_957_528;
    match account.order_status("WTCETH", order_id) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.cancel_order("WTCETH", order_id) {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.cancel_all_open_orders("WTCETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.get_balance("KNC") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }

    match account.trade_history("WTCETH") {
        Ok(answer) => println!("{:?}", answer),
        Err(e) => println!("Error: {:?}", e),
    }
}
```

### ERROR HANDLING

Provides more detailed error information

You can check out the [Binance Error Codes](https://github.com/binance-exchange/binance-official-api-docs/blob/master/errors.md)

```rust
use binance::errors::ErrorKind as BinanceLibErrorKind;

[...]

Err(err) => {
    println!("Can't put an order!");

    match err.0 {
        BinanceLibErrorKind::BinanceError(response) => match response.code {
            -1013_i16 => println!("Filter failure: LOT_SIZE!"),
            -2010_i16 => println!("Funds insufficient! {}", response.msg),
            _ => println!("Non-catched code {}: {}", response.code, response.msg),
        },
        BinanceLibErrorKind::Msg(msg) => {
            println!("Binancelib error msg: {}", msg)
        }
        _ => println!("Other errors: {}.", err.0),
    };
}
```

### TESTNET AND API CLUSTERS

You can overwrite the default binance api urls if there are performance issues with the endpoints.

You can check out the [Binance API Clusters](https://github.com/binance/binance-spot-api-docs/blob/master/rest-api.md#general-api-information).

The same is applicable for Testnet and Binance.US support. See example below:

```rust
let general: General = if use_testnet {
    let config = Config::default().set_rest_api_endpoint("https://testnet.binance.vision");
                                  // .set_ws_endpoint("wss://testnet.binance.vision/ws")
                                  // .set_futures_rest_api_endpoint("https://testnet.binancefuture.com/api")
                                  // .set_futures_ws_endpoint("https://testnet.binancefuture.com/ws")
    Binance::new_with_config(None, None, &config)
} else {
    Binance::new(None, None)
};
```

### DEMO TRADING

[Demo Trading](https://demo.binance.com) runs on real market prices with simulated funds and
has its own API keys. `Config::demo()` points every client at it
(`demo-api.binance.com`, `demo-fapi.binance.com` and the matching websocket hosts):

```rust
use binance::api::*;
use binance::config::Config;
use binance::account::Account;
use binance::futures::account::FuturesAccount;

let config = Config::demo();
let spot: Account = Binance::new_with_config(api_key.clone(), secret_key.clone(), &config);
let futures: FuturesAccount = Binance::new_with_config(api_key, secret_key, &config);
```

[examples/binance_demo_trading.rs](./examples/binance_demo_trading.rs) places, modifies and
cancels real orders on the demo exchange across spot, futures and TradFi contracts:

```sh
BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --example binance_demo_trading
```

### ORDER LISTS AND SMART ORDER ROUTING

```rust
use binance::account::*;

// OPO (one-pays-the-other): the sell is funded by what the buy receives, so the pending
// leg has no quantity. OTO, OTOCO and OPOCO work the same way with their own request type.
let list = account.new_opo_order_list(OpoOrderListRequest {
    symbol: "BTCUSDT".into(),
    working: OrderListLeg {
        order_type: Some(OrderType::Limit),
        side: Some(OrderSide::Buy),
        price: Some(90000.0),
        quantity: Some(0.001),
        time_in_force: Some(TimeInForce::GTC),
        ..Default::default()
    },
    pending: OrderListLeg {
        order_type: Some(OrderType::Limit),
        side: Some(OrderSide::Sell),
        price: Some(120000.0),
        time_in_force: Some(TimeInForce::GTC),
        ..Default::default()
    },
    list_client_order_id: None,
    new_order_resp_type: None,
    self_trade_prevention_mode: None,
})?;
account.cancel_order_list("BTCUSDT", Some(list.order_list_id as u64), None)?;

// Smart Order Routing, on the symbols listed under `sors` in the exchange information
let mut order = SorOrderRequest::new("BTCUSDT", OrderSide::Buy, OrderType::Limit, 0.5);
order.price = Some(31000.0);
order.time_in_force = Some(TimeInForce::GTC);
account.test_sor_order(order.clone())?; // validate only
account.sor_order(order)?;
```

`quoteNotionalLimit` (the most quote asset a `BUY` order may spend) is a field of
`OrderListLeg` for order lists, and a raw parameter of `custom_order_with_params` for single
orders. Symbols accept it when `market_quote_notional_limit_allowed` /
`limit_quote_notional_limit_allowed` is true in the exchange information.

New market data: `market.get_execution_rules(..)`, `get_reference_price(..)`,
`get_reference_price_calculation(..)` and `get_historical_block_trades(..)`.

### FUTURES

```rust
use binance::api::*;
use binance::account::OrderSide;
use binance::futures::account::*;
use binance::futures::market::FuturesMarket;

let market: FuturesMarket = Binance::new(None, None);
let account: FuturesAccount = Binance::new(api_key, secret_key);

let price = market.get_price_v2("BTCUSDT")?.price;

// LIMIT and MARKET orders
let mut order = CustomOrderRequest::new("BTCUSDT", OrderSide::Buy, OrderType::Limit);
order.qty = Some(0.003);
order.price = Some(40000.0);
order.time_in_force = Some(TimeInForce::GTC);
account.test_order(order.clone())?; // validate only
let placed = account.custom_order(order)?;

// Change price and quantity of up to 5 orders at once
account.modify_batch_orders(vec![ModifyOrderRequest {
    symbol: "BTCUSDT".into(),
    side: OrderSide::Buy,
    order_id: Some(placed.order_id),
    orig_client_order_id: None,
    quantity: 0.004,
    price: Some(39000.0),
    price_match: None,
    modify_id: None,
    reduce_only: None,
}])?;
account.cancel_order("BTCUSDT", placed.order_id)?;

// Conditional orders (stop, take profit, trailing stop) go through the Algo service
let mut stop = CustomOrderRequest::new("BTCUSDT", OrderSide::Sell, OrderType::StopMarket);
stop.stop_price = Some(35000.0);
stop.close_position = Some(true);
let algo = account.custom_algo_order(stop)?;
account.cancel_algo_order(algo.algo_id)?;
```

Also available: convert (`get_convert_pairs`, `get_convert_quote`, `accept_convert_quote`,
`get_convert_order_status`), order / trade / income history downloads
(`get_order_history_download_id` and friends) and `get_pm_account_info`.

### TRADFI PERPETUALS

Stocks, ETFs, commodities and FX trade on USDⓈ-M futures as TradFi perpetuals (`TSLAUSDT`,
`NVDAUSDT`, `SPYUSDT`, `XAUUSDT`, ...). They are regular futures symbols: every
`FuturesMarket` and `FuturesAccount` method works on them unchanged. What is specific to
them:

- the contract type is `TRADIFI_PERPETUAL` (Binance's spelling), exposed as
  `Symbol::is_tradfi()`; `underlying_type` names the market (`EQUITY`, `COMMODITY`, `FX`,
  `HK_EQUITY`, `KR_EQUITY`, ...)
- each market has trading sessions, see `get_trading_schedule()` and the `tradingSession`
  websocket stream
- leverage caps are low (5x on equities). Lower the symbol's leverage first, otherwise
  orders fail with `-2027`
- limit prices must stay within 3% of the mark price
- the account must have signed the TradFi-Perps agreement once, on the website or with
  `account.sign_tradfi_perps_agreement()`

```rust
use binance::api::*;
use binance::account::OrderSide;
use binance::futures::account::*;
use binance::futures::general::FuturesGeneral;
use binance::futures::market::FuturesMarket;

let general: FuturesGeneral = Binance::new(None, None);
let market: FuturesMarket = Binance::new(None, None);
let account: FuturesAccount = Binance::new(api_key, secret_key);

// Which TradFi contracts exist?
let info = general.exchange_info()?;
for symbol in info.symbols.iter().filter(|s| s.is_tradfi()) {
    println!("{} {:?}", symbol.symbol, symbol.underlying_type);
}

// Is the stock market open? Sessions are PRE_MARKET, REGULAR, AFTER_MARKET, OVERNIGHT
// or NO_TRADING.
let schedule = market.get_trading_schedule()?;
for session in &schedule.market_schedules["EQUITY"].sessions {
    println!("{} -> {}: {}", session.start_time, session.end_time, session.session_type);
}

// Buy 0.1 TSLA at market with 5x leverage, then close the position
account.change_initial_leverage("TSLAUSDT", 5)?;
account.market_buy("TSLAUSDT", 0.1)?;

let mut close = CustomOrderRequest::new("TSLAUSDT", OrderSide::Sell, OrderType::Market);
close.qty = Some(0.1);
close.reduce_only = Some(true);
account.custom_order(close)?;
```

A complete walk-through (limit order, market order, stop loss, position, close) is in
[examples/binance_futures_tradfi.rs](./examples/binance_futures_tradfi.rs).

### USER STREAM CONFIGURATION

Binance retired the `listenKey` based spot user data stream (`POST /api/v3/userDataStream`)
on 2026-02-20. Spot account events are now delivered through the WebSocket API
(`wss://ws-api.binance.com:443/ws-api/v3`) after a signed `userDataStream.subscribe.signature`
request, which `WebSockets::connect_user_data_stream` sends for you. HMAC API keys work; no
`session.logon` is needed. Events arrive wrapped in `{"subscriptionId": n, "event": {...}}`
and are unwrapped before reaching your handler.

USDⓈ-M futures still use a `listenKey` (`FuturesUserStream::start`), connected through the
routed `/private` endpoint (`wss://fstream.binance.com/private/ws/<listenKey>`), which
`FuturesWebSockets::connect` picks automatically.

#### USER STREAM

```rust
use binance::config::Config;
use binance::websockets::*;
use std::sync::atomic::{AtomicBool};

fn main() {
    let keep_running = AtomicBool::new(true); // Used to control the event loop
    let config = Config::default(); // Config::testnet() for the Spot testnet

    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
        match event {
            WebsocketEvent::OutboundAccountPosition(position) => {
                for balance in &position.balances {
                    println!("Asset: {}, free: {}, locked: {}", balance.asset, balance.free, balance.locked);
                }
            },
            WebsocketEvent::OrderTrade(trade) => {
                println!("Symbol: {}, Side: {}, Price: {}, Execution Type: {}", trade.symbol, trade.side, trade.price, trade.execution_type);
            },
            WebsocketEvent::EventStreamTerminated(_) => {
                println!("Subscription closed, reconnect");
            },
            _ => (),
        };
        Ok(())
    });

    web_socket.connect_user_data_stream("YOUR_KEY", "YOUR_SECRET", &config).unwrap(); // check error
    if let Err(e) = web_socket.event_loop(&keep_running) {
        println!("Error: {:?}", e);
    }
}
```

To receive only some events, subscribe with a filter (values of a key are ORed, keys are
ANDed):

```rust
let filter = UserDataStreamFilter {
    event_types: vec!["executionReport".into()],
    symbols: vec!["BTCUSDT".into()],
    execution_types: vec!["TRADE".into()],
    ..Default::default()
};
web_socket.connect_user_data_stream_with_filter("YOUR_KEY", "YOUR_SECRET", &config, &filter)?;
```

#### TRADES

```rust
use binance::websockets::*;
use std::sync::atomic::{AtomicBool};

fn main() {
    let keep_running = AtomicBool::new(true); // Used to control the event loop
    let agg_trade = format!("!ticker@arr"); // All Symbols
    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
	match event {
        // 24hr rolling window ticker statistics for all symbols that changed in an array.
	    WebsocketEvent::DayTickerAll(ticker_events) => {
	        for tick_event in ticker_events {
		    if tick_event.symbol == "BTCUSDT" {
			let btcusdt: f32 = tick_event.average_price.parse().unwrap();
			let btcusdt_close: f32 = tick_event.current_close.parse().unwrap();
			println!("{} - {}", btcusdt, btcusdt_close);
		    }
		}
	    },
	    _ => (),
        };

        Ok(())
    });

    web_socket.connect(&agg_trade).unwrap(); // check error
    if let Err(e) = web_socket.event_loop(&keep_running) {
	match e {
	    err => {
	        println!("Error: {:?}", err);
	    }
	}
     }
}
```

#### KLINE

```rust
use binance::websockets::*;
use std::sync::atomic::{AtomicBool};

fn main() {
    let keep_running = AtomicBool::new(true); // Used to control the event loop
    let kline = format!("{}", "ethbtc@kline_1m");
    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
        match event {
            WebsocketEvent::Kline(kline_event) => {
                println!("Symbol: {}, high: {}, low: {}", kline_event.kline.symbol, kline_event.kline.low, kline_event.kline.high);
            },
            _ => (),
        };
        Ok(())
    });
 
    web_socket.connect(&kline).unwrap(); // check error
    if let Err(e) = web_socket.event_loop(&keep_running) {
        match e {
          err => {
             println!("Error: {:?}", err);
          }
        }
     }
     web_socket.disconnect().unwrap();
}

```

#### MULTIPLE STREAMS

```rust
use binance::websockets::*;
use std::sync::atomic::{AtomicBool};

fn main() {
    let endpoints = ["ETHBTC", "BNBETH"]
        .map(|symbol| format!("{}@depth@100ms", symbol.to_lowercase()));

    let keep_running = AtomicBool::new(true);
    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
        if let WebsocketEvent::DepthOrderBook(depth_order_book) = event {
            println!("{:?}", depth_order_book);
        }

        Ok(())
    });

    web_socket.connect_multiple_streams(&endpoints).unwrap(); // check error
    if let Err(e) = web_socket.event_loop(&keep_running) {
        println!("Error: {:?}", e);
    }
    web_socket.disconnect().unwrap();
}

```

### Other Exchanges

If you use [Bitfinex](https://www.bitfinex.com/) check out my [Rust library for bitfinex API](https://github.com/wisespace-io/bitfinex-rs)
