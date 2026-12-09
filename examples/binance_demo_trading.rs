//! End-to-end run against Binance Demo Trading (real prices, simulated funds).
//!
//! Places, modifies and cancels real orders on the demo exchange, so it doubles as a live
//! test of the order endpoints. Create demo API keys on <https://demo.binance.com> and run:
//!
//! ```sh
//! BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --example binance_demo_trading
//! ```
//!
//! Every order placed here is cancelled or closed again before the run ends.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};

use binance::account::{
    Account, OpoOrderListRequest, OrderListLeg, OrderSide, OrderType, OtoOrderListRequest,
    SorOrderRequest, TimeInForce,
};
use binance::api::Binance;
use binance::config::Config;
use binance::errors::Result;
use binance::futures::account::{
    CustomOrderRequest, FuturesAccount, ModifyOrderRequest, OrderType as FuturesOrderType,
    TimeInForce as FuturesTimeInForce,
};
use binance::futures::general::FuturesGeneral;
use binance::futures::market::FuturesMarket;
use binance::futures::model::{BatchModifyResponse, BatchOrderResponse};
use binance::market::Market;
use binance::websockets::{UserDataStreamFilter, WebSockets, WebsocketEvent};

const SYMBOL: &str = "BTCUSDT";

thread_local! {
    static FAILURES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Print the outcome of one step and remember failures for the final summary.
fn check<T>(name: &str, result: Result<T>) -> Option<T> {
    match result {
        Ok(value) => {
            println!("  ok    {}", name);
            Some(value)
        }
        Err(e) => {
            println!("  FAIL  {}: {:?}", name, e.kind());
            FAILURES.with(|f| f.borrow_mut().push(name.to_string()));
            None
        }
    }
}

fn round_to(value: f64, step: f64) -> f64 {
    let digits = (-step.log10()).round().max(0.0) as i32;
    let factor = 10f64.powi(digits);
    ((value / step).floor() * step * factor).round() / factor
}

fn main() {
    let api_key = std::env::var("BINANCE_APIKEY").expect("BINANCE_APIKEY is not set");
    let secret = std::env::var("BINANCE_SECRET").expect("BINANCE_SECRET is not set");
    let config = Config::demo().set_recv_window(10_000);

    spot(&api_key, &secret, &config);
    futures(&api_key, &secret, &config);
    tradfi(&api_key, &secret, &config);

    let failures = FAILURES.with(|f| f.borrow().clone());
    if failures.is_empty() {
        println!("\nAll steps passed");
    } else {
        println!("\n{} step(s) failed: {:?}", failures.len(), failures);
        std::process::exit(1);
    }
}

fn spot(api_key: &str, secret: &str, config: &Config) {
    println!("== Spot ({})", config.rest_api_endpoint);
    let market: Market = Binance::new_with_config(None, None, config);
    let account: Account =
        Binance::new_with_config(Some(api_key.into()), Some(secret.into()), config);

    // New market data endpoints
    if let Some(rules) = check(
        "executionRules",
        market.get_execution_rules(SYMBOL.to_string()),
    ) {
        println!("        {:?}", rules.symbol_rules[0].rules);
    }
    check(
        "executionRules (symbols)",
        market.get_execution_rules_for_symbols(&[SYMBOL, "ETHUSDT"]),
    );
    if let Some(reference) = check("referencePrice", market.get_reference_price(SYMBOL)) {
        println!("        {:?}", reference);
    }
    if let Some(calculation) = check(
        "referencePrice/calculation",
        market.get_reference_price_calculation(SYMBOL),
    ) {
        println!("        {:?}", calculation);
    }
    if let Some(trades) = check(
        "historicalBlockTrades",
        market.get_historical_block_trades(SYMBOL, 0, 10),
    ) {
        println!("        {} block trades", trades.len());
    }
    check("depth 7500", market.get_custom_depth(SYMBOL, 7500));

    let Some(price) = check("price", market.get_price(SYMBOL)).map(|p| p.price) else {
        return;
    };
    let below = round_to(price * 0.8, 0.01);
    let above = round_to(price * 1.2, 0.01);
    let qty = 0.001;

    // A resting limit order, queried and cancelled
    if let Some(order) = check(
        "limit buy",
        account.custom_order(
            SYMBOL,
            qty,
            below,
            None,
            OrderSide::Buy,
            OrderType::Limit,
            TimeInForce::GTC,
            None,
        ),
    ) {
        println!("        order {} {}", order.order_id, order.status);
        check("order status", account.order_status(SYMBOL, order.order_id));
        check("cancel order", account.cancel_order(SYMBOL, order.order_id));
    }

    // A market round trip: buy, then sell the same quantity back
    if let Some(order) = check("market buy", account.market_buy(SYMBOL, qty)) {
        println!(
            "        filled {} for {} USDT",
            order.executed_qty, order.cummulative_quote_qty
        );
        check("market sell", account.market_sell(SYMBOL, qty));
    }

    // OTO: a buy that, once filled, places a sell
    if let Some(list) = check(
        "order list OTO",
        account.new_oto_order_list(OtoOrderListRequest {
            symbol: SYMBOL.into(),
            working: OrderListLeg {
                order_type: Some(OrderType::Limit),
                side: Some(OrderSide::Buy),
                price: Some(below),
                quantity: Some(qty),
                time_in_force: Some(TimeInForce::GTC),
                ..Default::default()
            },
            pending: OrderListLeg {
                order_type: Some(OrderType::Limit),
                side: Some(OrderSide::Sell),
                price: Some(above),
                quantity: Some(qty),
                time_in_force: Some(TimeInForce::GTC),
                ..Default::default()
            },
            list_client_order_id: None,
            new_order_resp_type: None,
            self_trade_prevention_mode: None,
        }),
    ) {
        println!(
            "        list {} {}",
            list.order_list_id, list.contingency_type
        );
        check(
            "cancel OTO",
            account.cancel_order_list(SYMBOL, Some(list.order_list_id as u64), None),
        );
    }

    // OPO: like OTO, but the pending sell is funded by what the working buy receives
    if let Some(list) = check(
        "order list OPO",
        account.new_opo_order_list(OpoOrderListRequest {
            symbol: SYMBOL.into(),
            working: OrderListLeg {
                order_type: Some(OrderType::Limit),
                side: Some(OrderSide::Buy),
                price: Some(below),
                quantity: Some(qty),
                time_in_force: Some(TimeInForce::GTC),
                ..Default::default()
            },
            pending: OrderListLeg {
                order_type: Some(OrderType::Limit),
                side: Some(OrderSide::Sell),
                price: Some(above),
                time_in_force: Some(TimeInForce::GTC),
                ..Default::default()
            },
            list_client_order_id: None,
            new_order_resp_type: None,
            self_trade_prevention_mode: None,
        }),
    ) {
        println!(
            "        list {} {}",
            list.order_list_id, list.contingency_type
        );
        check(
            "cancel OPO",
            account.cancel_order_list(SYMBOL, Some(list.order_list_id as u64), None),
        );
    }

    // Smart Order Routing is not enabled on the demo exchange: expect a Binance error,
    // which still proves the request is well formed and signed.
    let mut sor = SorOrderRequest::new(SYMBOL, OrderSide::Buy, OrderType::Limit, qty);
    sor.price = Some(below);
    sor.time_in_force = Some(TimeInForce::GTC);
    match account.test_sor_order(sor) {
        Ok(()) => println!("  ok    SOR test order"),
        Err(e) => println!(
            "  note  SOR test order rejected by the exchange: {:?}",
            e.kind()
        ),
    }

    // quoteNotionalLimit goes through the raw parameters of custom_order_with_params
    let mut params = BTreeMap::new();
    params.insert("quoteNotionalLimit".to_string(), "100".to_string());
    match account.custom_order_with_params(
        SYMBOL,
        qty,
        below,
        None,
        OrderSide::Buy,
        OrderType::Limit,
        TimeInForce::GTC,
        None,
        params,
    ) {
        Ok(order) => {
            println!(
                "  ok    quoteNotionalLimit order, limit {:?}",
                order.quote_notional_limit
            );
            check("cancel order", account.cancel_order(SYMBOL, order.order_id));
        }
        Err(e) => println!("  note  quoteNotionalLimit not enabled yet: {:?}", e.kind()),
    }

    user_data_stream(api_key, secret, config, &account, below, qty);
}

/// Subscribe to execution reports only, place an order and wait for its events.
fn user_data_stream(
    api_key: &str, secret: &str, config: &Config, account: &Account, price: f64, qty: f64,
) {
    let keep_running = AtomicBool::new(true);
    let reports = RefCell::new(Vec::new());
    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
        match event {
            WebsocketEvent::OrderTrade(report) => {
                reports.borrow_mut().push(report.execution_type.clone());
                if report.execution_type == "CANCELED" {
                    keep_running.store(false, Ordering::Relaxed);
                }
            }
            other => reports.borrow_mut().push(format!("unexpected {:?}", other)),
        }
        Ok(())
    });
    let filter = UserDataStreamFilter {
        event_types: vec!["executionReport".into()],
        symbols: vec![SYMBOL.into()],
        ..Default::default()
    };
    if check(
        "user data stream subscribe (filtered)",
        web_socket.connect_user_data_stream_with_filter(api_key, secret, config, &filter),
    )
    .is_none()
    {
        return;
    }
    // Give up after 30 seconds without a message instead of waiting forever
    if let Some((socket, _)) = web_socket.socket.as_mut() {
        if let tungstenite::stream::MaybeTlsStream::NativeTls(tls) = socket.get_mut() {
            let _ = tls
                .get_ref()
                .set_read_timeout(Some(std::time::Duration::from_secs(30)));
        }
    }
    if let Some(order) = check(
        "limit buy (stream)",
        account.custom_order(
            SYMBOL,
            qty,
            price,
            None,
            OrderSide::Buy,
            OrderType::Limit,
            TimeInForce::GTC,
            None,
        ),
    ) {
        check("cancel order", account.cancel_order(SYMBOL, order.order_id));
        check(
            "user data stream events",
            match web_socket.event_loop(&keep_running) {
                // The loop reports a normal stop as an error
                Err(e) if keep_running.load(Ordering::Relaxed) => Err(e),
                _ => Ok(()),
            },
        );
    }
    let _ = web_socket.disconnect();
    println!("        execution reports: {:?}", reports.borrow());
}

fn futures(api_key: &str, secret: &str, config: &Config) {
    println!("== USD-M Futures ({})", config.futures_rest_api_endpoint);
    let market: FuturesMarket = Binance::new_with_config(None, None, config);
    let account: FuturesAccount =
        Binance::new_with_config(Some(api_key.into()), Some(secret.into()), config);

    if let Some(schedule) = check("tradingSchedule", market.get_trading_schedule()) {
        println!(
            "        markets: {:?}",
            schedule.market_schedules.keys().collect::<Vec<_>>()
        );
    }
    check("ticker/price v2 (all)", market.get_all_prices_v2());
    let Some(price) = check("ticker/price v2", market.get_price_v2(SYMBOL)).map(|p| p.price) else {
        return;
    };
    let below = round_to(price * 0.95, 0.1);
    let qty = 0.003;

    let limit = |price: f64| {
        let mut order = CustomOrderRequest::new(SYMBOL, OrderSide::Buy, FuturesOrderType::Limit);
        order.qty = Some(qty);
        order.price = Some(price);
        order.time_in_force = Some(FuturesTimeInForce::GTC);
        order
    };

    check("order/test", account.test_order(limit(below)));

    // Two resting orders placed in a batch, both modified in a batch, then cancelled
    let placed = check(
        "batch orders",
        account.custom_batch_orders(vec![limit(below), limit(below - 100.0)]),
    )
    .unwrap_or_default();
    let mut order_ids = Vec::new();
    for response in placed {
        match response {
            BatchOrderResponse::Order(order) => order_ids.push(order.order_id),
            BatchOrderResponse::Error { code, msg } => {
                check::<()>("batch order", Err(format!("{} {}", code, msg).into()));
            }
        }
    }
    if !order_ids.is_empty() {
        let modifications = order_ids
            .iter()
            .enumerate()
            .map(|(i, order_id)| ModifyOrderRequest {
                symbol: SYMBOL.into(),
                side: OrderSide::Buy,
                order_id: Some(*order_id),
                orig_client_order_id: None,
                quantity: qty + 0.001,
                price: Some(below - 200.0 - 100.0 * i as f64),
                price_match: None,
                modify_id: None,
                reduce_only: None,
            })
            .collect();
        if let Some(modified) = check(
            "modify batch orders",
            account.modify_batch_orders(modifications),
        ) {
            for response in modified {
                match response {
                    BatchModifyResponse::Order(order) => println!(
                        "        order {} now {} @ {}",
                        order.order_id, order.orig_qty, order.price
                    ),
                    BatchModifyResponse::Error { code, msg } => {
                        check::<()>("modified order", Err(format!("{} {}", code, msg).into()));
                    }
                }
            }
        }
        check(
            "cancel batch orders",
            account.cancel_batch_orders(SYMBOL, &order_ids),
        );
    }

    // A market round trip, closed with a reduce-only order
    if let Some(order) = check("market buy", account.market_buy(SYMBOL, qty)) {
        println!("        order {} {}", order.order_id, order.status);
        let mut close = CustomOrderRequest::new(SYMBOL, OrderSide::Sell, FuturesOrderType::Market);
        close.qty = Some(qty);
        close.reduce_only = Some(true);
        check("market close", account.custom_order(close));
    }

    // A conditional order through the Algo service
    let mut stop = CustomOrderRequest::new(SYMBOL, OrderSide::Sell, FuturesOrderType::StopMarket);
    stop.qty = Some(qty);
    stop.stop_price = Some(below);
    if let Some(algo) = check("algo order", account.custom_algo_order(stop)) {
        println!("        algo {} {}", algo.algo_id, algo.algo_status);
        check("cancel algo order", account.cancel_algo_order(algo.algo_id));
    }

    // History downloads: the demo exchange answers without a download id
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let week_ago = now - 7 * 24 * 3600 * 1000;
    for (name, result) in [
        (
            "order/asyn",
            account.get_order_history_download_id(week_ago, now),
        ),
        (
            "trade/asyn",
            account.get_trade_history_download_id(week_ago, now),
        ),
        (
            "income/asyn",
            account.get_income_history_download_id(week_ago, now),
        ),
    ] {
        if let Some(download) = check(name, result) {
            println!("        download id {:?}", download.download_id);
        }
    }

    // Not available on the demo exchange; shown for completeness.
    match account.get_convert_pairs("USDT".to_string(), None) {
        Ok(pairs) => println!("  ok    convert pairs: {}", pairs.len()),
        Err(e) => println!("  note  convert is not available here: {}", e),
    }
}

/// TradFi perpetuals (stocks, ETFs, commodities, FX) are regular USD-M symbols whose
/// contract type is `TRADIFI_PERPETUAL`: same endpoints, plus trading sessions.
///
/// Trading them requires the TradFi-Perps agreement to be signed once per account, on the
/// website or with `FuturesAccount::sign_tradfi_perps_agreement`. This example never signs
/// it for you: without it the orders below are reported as failed.
fn tradfi(api_key: &str, secret: &str, config: &Config) {
    println!(
        "== TradFi perpetuals ({})",
        config.futures_rest_api_endpoint
    );
    let general: FuturesGeneral = Binance::new_with_config(None, None, config);
    let market: FuturesMarket = Binance::new_with_config(None, None, config);
    let account: FuturesAccount =
        Binance::new_with_config(Some(api_key.into()), Some(secret.into()), config);

    let Some(info) = check("exchangeInfo", general.exchange_info()) else {
        return;
    };
    let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
    for symbol in info.symbols.iter().filter(|s| s.is_tradfi()) {
        *kinds
            .entry(symbol.underlying_type.clone().unwrap_or_default())
            .or_default() += 1;
    }
    println!("        TradFi symbols by underlying: {:?}", kinds);

    if let Some(schedule) = check("tradingSchedule", market.get_trading_schedule()) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        for (name, market_schedule) in &schedule.market_schedules {
            let current = market_schedule
                .sessions
                .iter()
                .find(|s| s.start_time <= now && now < s.end_time);
            println!(
                "        {:<10} {}",
                name,
                current.map(|s| s.session_type.as_str()).unwrap_or("-")
            );
        }
    }

    // One commodity and one equity contract
    for symbol in ["XAUUSDT", "TSLAUSDT"] {
        let Some(details) = info.symbols.iter().find(|s| s.symbol == symbol) else {
            println!("  note  {} is not listed here", symbol);
            continue;
        };
        println!(
            "  --    {} ({}, {})",
            symbol,
            details.underlying_type.as_deref().unwrap_or("?"),
            details.status
        );
        let tick = 10f64.powi(-(details.price_precision.min(2) as i32));
        let step = 10f64.powi(-(details.quantity_precision as i32));

        check(&format!("{} depth", symbol), market.get_depth(symbol));
        check(
            &format!("{} klines", symbol),
            market.get_klines(symbol, "1h", 5, None, None),
        );
        check(
            &format!("{} mark price", symbol),
            market.get_mark_price(symbol),
        );
        check(
            &format!("{} 24h stats", symbol),
            market.get_24h_price_stats(symbol),
        );
        let Some(price) =
            check(&format!("{} price", symbol), market.get_price_v2(symbol)).map(|p| p.price)
        else {
            continue;
        };
        // Worth about 20 USDT, rounded up to the lot size
        let qty = round_to(20.0 / price + step, step);
        // TradFi limit prices must stay within 3% of the mark price
        let below = round_to(price * 0.975, tick);

        // TradFi contracts cap leverage much lower than crypto ones (5x for equities); an
        // account leverage above the cap leaves no allowed position (error -2027).
        if let Some(brackets) = check(
            &format!("{} leverage brackets", symbol),
            account.get_leverage_brackets(symbol.to_string()),
        ) {
            let max_leverage = brackets[0].brackets[0].initial_leverage;
            let current = account
                .get_symbol_config(symbol.to_string())
                .ok()
                .and_then(|c| c.first().map(|c| c.leverage));
            if !matches!(current, Some(c) if c <= max_leverage) {
                check(
                    &format!("{} set leverage {}x", symbol, max_leverage),
                    account.change_initial_leverage(symbol, max_leverage as u8),
                );
            }
        }

        let mut limit = CustomOrderRequest::new(symbol, OrderSide::Buy, FuturesOrderType::Limit);
        limit.qty = Some(qty);
        limit.price = Some(below);
        limit.time_in_force = Some(FuturesTimeInForce::GTC);
        if let Some(order) = check(
            &format!("{} limit buy", symbol),
            account.custom_order(limit),
        ) {
            println!("        order {} {} @ {}", order.order_id, qty, below);
            check(
                &format!("{} cancel", symbol),
                account.cancel_order(symbol, order.order_id),
            );
        }

        if check(
            &format!("{} market buy", symbol),
            account.market_buy(symbol, qty),
        )
        .is_some()
        {
            let mut close =
                CustomOrderRequest::new(symbol, OrderSide::Sell, FuturesOrderType::Market);
            close.qty = Some(qty);
            close.reduce_only = Some(true);
            check(
                &format!("{} market close", symbol),
                account.custom_order(close),
            );
        }
    }
}
