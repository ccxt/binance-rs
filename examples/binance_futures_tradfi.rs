//! Trading TradFi perpetuals (stocks, ETFs, commodities, FX) on USD-M futures.
//!
//! TradFi contracts are regular USD-M symbols: every market data and order method of
//! `FuturesMarket` and `FuturesAccount` works on them unchanged. What differs:
//!
//! - their contract type is `TRADIFI_PERPETUAL` (`Symbol::is_tradfi`) and `underlying_type`
//!   tells the market: `EQUITY`, `COMMODITY`, `FX`, `HK_EQUITY`, `KR_EQUITY`, ...
//! - each market has trading sessions (`get_trading_schedule`); outside of them orders
//!   may be restricted
//! - leverage caps are low (5x on equities): lower the symbol leverage first, or orders
//!   fail with `-2027`
//! - limit prices must stay within 3% of the mark price
//! - the account must have signed the TradFi-Perps agreement once, on the website or with
//!   `account.sign_tradfi_perps_agreement()`
//!
//! Runs against Demo Trading, with keys from <https://demo.binance.com>:
//!
//! ```sh
//! BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --example binance_futures_tradfi
//! ```

// The crate's error type is large by design; fine for an example's `main`.
#![allow(clippy::result_large_err)]

use binance::account::OrderSide;
use binance::api::Binance;
use binance::config::Config;
use binance::errors::Result;
use binance::futures::account::{CustomOrderRequest, FuturesAccount, OrderType, TimeInForce};
use binance::futures::general::FuturesGeneral;
use binance::futures::market::FuturesMarket;

/// Gold. Try "TSLAUSDT", "NVDAUSDT", "SPYUSDT", "XAGUSDT", ...
const SYMBOL: &str = "XAUUSDT";

fn main() -> Result<()> {
    let api_key = std::env::var("BINANCE_APIKEY").ok();
    let secret = std::env::var("BINANCE_SECRET").ok();
    // Use `Config::default()` for the live exchange.
    let config = Config::demo();

    let general: FuturesGeneral = Binance::new_with_config(None, None, &config);
    let market: FuturesMarket = Binance::new_with_config(None, None, &config);
    let account: FuturesAccount = Binance::new_with_config(api_key, secret, &config);

    // 1. Find the TradFi contracts
    let info = general.exchange_info()?;
    let tradfi: Vec<_> = info
        .symbols
        .iter()
        .filter(|s| s.is_tradfi() && s.status == "TRADING")
        .collect();
    println!("{} TradFi contracts trading, for example:", tradfi.len());
    for symbol in tradfi.iter().take(5) {
        println!(
            "  {:<10} {}",
            symbol.symbol,
            symbol.underlying_type.as_deref().unwrap_or("")
        );
    }
    let symbol = info
        .symbols
        .iter()
        .find(|s| s.symbol == SYMBOL)
        .expect("symbol not listed");

    // 2. Is its market open?
    let schedule = market.get_trading_schedule()?;
    let market_name = symbol.underlying_type.clone().unwrap_or_default();
    if let Some(sessions) = schedule.market_schedules.get(&market_name) {
        let now = general.get_server_time()?.server_time;
        let session = sessions
            .sessions
            .iter()
            .find(|s| s.start_time <= now && now < s.end_time);
        println!(
            "{} session: {}",
            market_name,
            session
                .map(|s| s.session_type.as_str())
                .unwrap_or("unknown")
        );
    }

    // 3. Market data, same calls as for crypto contracts
    let price = market.get_price_v2(SYMBOL)?.price;
    let mark = market.get_mark_price(SYMBOL)?;
    println!(
        "{} last {} mark {} funding {}",
        SYMBOL, price, mark.mark_price, mark.last_funding_rate
    );

    // 4. Keep the leverage within the contract's cap
    let max_leverage =
        account.get_leverage_brackets(SYMBOL.to_string())?[0].brackets[0].initial_leverage;
    let leverage = max_leverage.min(5) as u8;
    account.change_initial_leverage(SYMBOL, leverage)?;
    println!("leverage set to {}x (cap {}x)", leverage, max_leverage);

    // 5. A limit buy 2% below the market, then cancel it
    let tick = 10f64.powi(-(symbol.price_precision.min(2) as i32));
    let step = 10f64.powi(-(symbol.quantity_precision as i32));
    let limit_price = (price * 0.98 / tick).floor() * tick;
    // About 20 USDT worth, rounded up to the lot size
    let qty = ((20.0 / price / step).ceil() * step * 1e8).round() / 1e8;

    let mut order = CustomOrderRequest::new(SYMBOL, OrderSide::Buy, OrderType::Limit);
    order.qty = Some(qty);
    order.price = Some((limit_price * 1e8).round() / 1e8);
    order.time_in_force = Some(TimeInForce::GTC);
    let placed = account.custom_order(order)?;
    println!(
        "limit buy {} {} @ {:?}: order {} {}",
        qty, SYMBOL, placed.price, placed.order_id, placed.status
    );
    account.cancel_order(SYMBOL, placed.order_id)?;
    println!("cancelled");

    // 6. Open a position at market with a stop loss, then close everything
    let bought = account.market_buy(SYMBOL, qty)?;
    println!("market buy: order {}", bought.order_id);

    let mut stop = CustomOrderRequest::new(SYMBOL, OrderSide::Sell, OrderType::StopMarket);
    stop.stop_price = Some((limit_price * 1e8).round() / 1e8);
    stop.close_position = Some(true);
    let stop = account.custom_algo_order(stop)?;
    println!(
        "stop loss: algo order {} {}",
        stop.algo_id, stop.algo_status
    );

    for position in account.position_information_v3(SYMBOL.to_string())? {
        println!(
            "position {} entry {} pnl {}",
            position.position_amount, position.entry_price, position.unrealized_profit
        );
    }

    account.cancel_algo_order(stop.algo_id)?;
    let mut close = CustomOrderRequest::new(SYMBOL, OrderSide::Sell, OrderType::Market);
    close.qty = Some(qty);
    close.reduce_only = Some(true);
    account.custom_order(close)?;
    println!("position closed");

    Ok(())
}
