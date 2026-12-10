//! Tests for the endpoints, models and stream events added in the December 2026 API
//! catch-up. Response bodies are the examples of the Binance documentation.

use binance::account::{
    Account, OpoOrderListRequest, OpocoOrderListRequest, OrderListLeg, OrderSide, OrderType,
    SorOrderRequest, TimeInForce,
};
use binance::api::Binance;
use binance::config::Config;
use binance::futures::account::{
    CustomOrderRequest, FuturesAccount, ModifyOrderRequest, OrderType as FuturesOrderType,
    TimeInForce as FuturesTimeInForce,
};
use binance::futures::market::FuturesMarket;
use binance::futures::model::BatchModifyResponse;
use binance::futures::websockets::{FuturesStreamRoute, FuturesWebSockets, FuturesWebsocketEvent};
use binance::market::Market;
use binance::util::sign_hmac;
use binance::websockets::{
    user_data_stream_subscribe_request_with_filter, UserDataStreamFilter, WebSockets,
    WebsocketEvent,
};
use mockito::{Matcher, Server, ServerGuard};
use std::cell::RefCell;
use std::rc::Rc;

fn spot_config(server: &ServerGuard) -> Config {
    Config::default()
        .set_rest_api_endpoint(server.url())
        .set_recv_window(1234)
}

fn futures_config(server: &ServerGuard) -> Config {
    Config::default()
        .set_futures_rest_api_endpoint(server.url())
        .set_recv_window(1234)
}

const ORDER_LIST: &str = r#"{
    "orderListId": 0, "contingencyType": "OTO", "listStatusType": "EXEC_STARTED",
    "listOrderStatus": "EXECUTING", "listClientOrderId": "H94qCqO27P74OEiO4X8HOG",
    "transactionTime": 1762998011671, "symbol": "BTCUSDT",
    "orders": [
        {"symbol": "BTCUSDT", "orderId": 2, "clientOrderId": "JX6xfdjo0wysiGumfHNmPu"},
        {"symbol": "BTCUSDT", "orderId": 3, "clientOrderId": "2ZJCY0IjOhuYIMLGN8kU8S"}
    ]
}"#;

#[test]
fn demo_config_points_at_demo_trading() {
    let config = Config::demo();
    assert_eq!(config.rest_api_endpoint, "https://demo-api.binance.com");
    assert_eq!(config.ws_endpoint, "wss://demo-stream.binance.com/ws");
    assert_eq!(
        config.ws_api_endpoint,
        "wss://demo-ws-api.binance.com/ws-api/v3"
    );
    assert_eq!(
        config.futures_rest_api_endpoint,
        "https://demo-fapi.binance.com"
    );
}

#[test]
fn spot_execution_rules() {
    let mut server = Server::new();
    let body = r#"{"symbolRules":[{"symbol":"BAZUSD","rules":[{"ruleType":"PRICE_RANGE",
        "bidLimitMultUp":"1.0001","bidLimitMultDown":"0.9999",
        "askLimitMultUp":"1.0001","askLimitMultDown":"0.9999"}]}]}"#;
    let by_symbol = server
        .mock("GET", "/api/v3/executionRules")
        .match_query(Matcher::Exact("symbol=BAZUSD".into()))
        .with_body(body)
        .create();
    let by_symbols = server
        .mock("GET", "/api/v3/executionRules")
        .match_query(Matcher::Exact(
            "symbols=%5B%22BAZUSD%22%2C%22FOOUSD%22%5D".into(),
        ))
        .with_body(body)
        .create();
    let by_status = server
        .mock("GET", "/api/v3/executionRules")
        .match_query(Matcher::Exact("symbolStatus=TRADING".into()))
        .with_body(body)
        .create();

    let market: Market = Binance::new_with_config(None, None, &spot_config(&server));
    let rules = market.get_execution_rules("BAZUSD".to_string()).unwrap();
    market
        .get_execution_rules_for_symbols(&["BAZUSD", "FOOUSD"])
        .unwrap();
    market.get_execution_rules_by_status("TRADING").unwrap();
    by_symbol.assert();
    by_symbols.assert();
    by_status.assert();

    let rule = &rules.symbol_rules[0].rules[0];
    assert_eq!(rules.symbol_rules[0].symbol, "BAZUSD");
    assert_eq!(rule.rule_type, "PRICE_RANGE");
    assert_eq!(rule.bid_limit_mult_up, Some(1.0001));
    assert_eq!(rule.ask_limit_mult_down, Some(0.9999));
}

#[test]
fn spot_reference_price() {
    let mut server = Server::new();
    let set = server
        .mock("GET", "/api/v3/referencePrice")
        .match_query(Matcher::Exact("symbol=BAZUSD".into()))
        .with_body(r#"{"symbol":"BAZUSD","referencePrice":"10.00","timestamp":1770736694138}"#)
        .create();
    let unset = server
        .mock("GET", "/api/v3/referencePrice")
        .match_query(Matcher::Exact("symbol=FOOUSD".into()))
        .with_body(r#"{"symbol":"FOOUSD","referencePrice":null,"timestamp":1770736694138}"#)
        .create();
    let mean = server
        .mock("GET", "/api/v3/referencePrice/calculation")
        .match_query(Matcher::Exact("symbol=BAZUSD".into()))
        .with_body(
            r#"{"symbol":"BAZUSD","calculationType":"ARITHMETIC_MEAN","bucketCount":10,"bucketWidthMs":1000}"#,
        )
        .create();
    let external = server
        .mock("GET", "/api/v3/referencePrice/calculation")
        .match_query(Matcher::Exact("symbol=FOOUSD".into()))
        .with_body(r#"{"symbol":"FOOUSD","calculationType":"EXTERNAL","externalCalculationId":42}"#)
        .create();

    let market: Market = Binance::new_with_config(None, None, &spot_config(&server));
    let price = market.get_reference_price("BAZUSD").unwrap();
    assert_eq!(price.reference_price, Some(10.0));
    assert_eq!(price.timestamp, 1770736694138);
    assert_eq!(
        market
            .get_reference_price("FOOUSD")
            .unwrap()
            .reference_price,
        None
    );
    let calculation = market.get_reference_price_calculation("BAZUSD").unwrap();
    assert_eq!(calculation.calculation_type, "ARITHMETIC_MEAN");
    assert_eq!(calculation.bucket_count, Some(10));
    assert_eq!(calculation.external_calculation_id, None);
    let calculation = market.get_reference_price_calculation("FOOUSD").unwrap();
    assert_eq!(calculation.external_calculation_id, Some(42));
    set.assert();
    unset.assert();
    mean.assert();
    external.assert();
}

#[test]
fn spot_historical_block_trades() {
    let mut server = Server::new();
    let mock = server
        .mock("GET", "/api/v3/historicalBlockTrades")
        .match_query(Matcher::Exact("fromId=582&limit=10&symbol=BNBBTC".into()))
        .with_body(
            r#"[{"id":582,"price":"0.052","qty":"5838","quoteQty":"303.576","time":1772506983321,"isBuyerMaker":true}]"#,
        )
        .create();
    let market: Market = Binance::new_with_config(None, None, &spot_config(&server));
    let trades = market
        .get_historical_block_trades("BNBBTC", 582, 10)
        .unwrap();
    mock.assert();
    assert_eq!(trades[0].id, 582);
    assert_eq!(trades[0].quote_qty, 303.576);
    assert!(trades[0].is_buyer_maker);
}

fn working_leg() -> OrderListLeg {
    OrderListLeg {
        order_type: Some(OrderType::Limit),
        side: Some(OrderSide::Buy),
        price: Some(100000.0),
        quantity: Some(0.01),
        time_in_force: Some(TimeInForce::GTC),
        ..Default::default()
    }
}

#[test]
fn spot_opo_order_list() {
    let mut server = Server::new();
    let mock = server
        .mock("POST", "/api/v3/orderList/opo")
        .match_query(Matcher::Regex(
            "pendingClientOrderId=x-TKT5PX2F[A-Za-z0-9]+&pendingPrice=120000&pendingSide=SELL&\
             pendingTimeInForce=GTC&pendingType=LIMIT&recvWindow=1234&symbol=BTCUSDT&\
             timestamp=\\d+&workingClientOrderId=x-TKT5PX2F[A-Za-z0-9]+&workingPrice=100000&\
             workingQuantity=0.01&workingQuoteNotionalLimit=1500&workingSide=BUY&\
             workingTimeInForce=GTC&workingType=LIMIT&signature=.*"
                .into(),
        ))
        .with_body(ORDER_LIST)
        .create();
    let account: Account = Binance::new_with_config(None, None, &spot_config(&server));
    let list = account
        .new_opo_order_list(OpoOrderListRequest {
            symbol: "BTCUSDT".into(),
            working: OrderListLeg {
                quote_notional_limit: Some(1500.0),
                ..working_leg()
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
        })
        .unwrap();
    mock.assert();
    assert_eq!(list.orders.len(), 2);
    assert_eq!(list.contingency_type, "OTO");
}

#[test]
fn spot_opoco_order_list() {
    let mut server = Server::new();
    let mock = server
        .mock("POST", "/api/v3/orderList/opoco")
        .match_query(Matcher::Regex(
            "pendingAboveClientOrderId=x-TKT5PX2F[A-Za-z0-9]+&\
             pendingAbovePegOffsetType=PRICE_LEVEL&pendingAbovePegOffsetValue=1&\
             pendingAbovePegPriceType=PRIMARY_PEG&pendingAbovePrice=120000&\
             pendingAboveType=LIMIT_MAKER&pendingBelowClientOrderId=x-TKT5PX2F[A-Za-z0-9]+&\
             pendingBelowStopPrice=90000&pendingBelowType=STOP_LOSS&pendingSide=SELL&\
             recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+&\
             workingClientOrderId=x-TKT5PX2F[A-Za-z0-9]+&workingPrice=100000&\
             workingQuantity=0.01&workingSide=BUY&workingTimeInForce=GTC&workingType=LIMIT&\
             signature=.*"
                .into(),
        ))
        .with_body(ORDER_LIST)
        .create();
    let account: Account = Binance::new_with_config(None, None, &spot_config(&server));
    account
        .new_opoco_order_list(OpocoOrderListRequest {
            symbol: "BTCUSDT".into(),
            working: working_leg(),
            pending_side: OrderSide::Sell,
            pending_above: OrderListLeg {
                order_type: Some(OrderType::LimitMaker),
                price: Some(120000.0),
                peg_price_type: Some("PRIMARY_PEG".into()),
                peg_offset_type: Some("PRICE_LEVEL".into()),
                peg_offset_value: Some(1),
                ..Default::default()
            },
            pending_below: OrderListLeg {
                order_type: Some(OrderType::StopLoss),
                stop_price: Some(90000.0),
                ..Default::default()
            },
            list_client_order_id: None,
            new_order_resp_type: None,
            self_trade_prevention_mode: None,
        })
        .unwrap();
    mock.assert();
}

#[test]
fn spot_sor_order() {
    let mut server = Server::new();
    let query = "newClientOrderId=my-id&price=31000&quantity=0.5&recvWindow=1234&side=BUY&\
                 symbol=BTCUSDT&timeInForce=GTC&timestamp=\\d+&type=LIMIT&signature=.*";
    let place = server
        .mock("POST", "/api/v3/sor/order")
        .match_query(Matcher::Regex(query.into()))
        .with_body(
            r#"{"symbol":"BTCUSDT","orderId":2,"orderListId":-1,"clientOrderId":"my-id",
            "transactTime":1689149087774,"price":"31000.00000000","origQty":"0.50000000",
            "executedQty":"0.50000000","origQuoteOrderQty":"0.000000",
            "cummulativeQuoteQty":"14000.00000000","status":"FILLED","timeInForce":"GTC",
            "type":"LIMIT","side":"BUY","workingTime":1689149087774,
            "fills":[{"matchType":"ONE_PARTY_TRADE_REPORT","price":"28000.00000000",
            "qty":"0.50000000","commission":"0.00000000","commissionAsset":"BTC",
            "tradeId":-1,"allocId":0}],
            "workingFloor":"SOR","selfTradePreventionMode":"NONE","usedSor":true}"#,
        )
        .create();
    let test = server
        .mock("POST", "/api/v3/sor/order/test")
        .match_query(Matcher::Regex(query.into()))
        .with_body("{}")
        .create();

    let request = || {
        let mut req = SorOrderRequest::new("BTCUSDT", OrderSide::Buy, OrderType::Limit, 0.5);
        req.price = Some(31000.0);
        req.time_in_force = Some(TimeInForce::GTC);
        req.new_client_order_id = Some("my-id".into());
        req
    };
    let account: Account = Binance::new_with_config(None, None, &spot_config(&server));
    let order = account.sor_order(request()).unwrap();
    account.test_sor_order(request()).unwrap();
    place.assert();
    test.assert();

    assert_eq!(order.used_sor, Some(true));
    assert_eq!(order.working_floor.as_deref(), Some("SOR"));
    let fill = &order.fills.unwrap()[0];
    assert_eq!(fill.trade_id, Some(-1));
    assert_eq!(fill.alloc_id, Some(0));
    assert_eq!(fill.match_type.as_deref(), Some("ONE_PARTY_TRADE_REPORT"));
}

#[test]
fn spot_order_response_with_quote_notional_limit_and_prevented_matches() {
    let order: binance::model::Transaction = serde_json::from_str(
        r#"{"symbol":"BTCUSDT","orderId":28,"orderListId":-1,"clientOrderId":"x",
        "transactTime":1507725176595,"price":"0.00000000","origQty":"10.00000000",
        "executedQty":"0.00000000","origQuoteOrderQty":"0.000000",
        "cummulativeQuoteQty":"0.00000000","status":"EXPIRED_IN_MATCH","timeInForce":"GTC",
        "type":"MARKET","side":"BUY","workingTime":1507725176595,
        "selfTradePreventionMode":"EXPIRE_TAKER","quoteNotionalLimit":"250.00000000",
        "expiryReason":"INSUFFICIENT_QUOTE_NOTIONAL_LIMIT","fills":[],
        "preventedMatches":[{"preventedMatchId":0,"makerOrderId":2,"price":"1.00000000",
        "takerPreventedQuantity":"1.00000000","makerPreventedQuantity":"1.00000000",
        "effectiveSelfTradePreventionMode":"DECREMENT"}]}"#,
    )
    .unwrap();
    assert_eq!(order.quote_notional_limit, Some(250.0));
    assert_eq!(
        order.expiry_reason.as_deref(),
        Some("INSUFFICIENT_QUOTE_NOTIONAL_LIMIT")
    );
    let prevented = &order.prevented_matches.unwrap()[0];
    assert_eq!(
        prevented.effective_self_trade_prevention_mode.as_deref(),
        Some("DECREMENT")
    );
}

fn spot_events(messages: &[&str]) -> Vec<WebsocketEvent> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let mut ws = WebSockets::new(move |event| {
        sink.borrow_mut().push(event);
        Ok(())
    });
    for msg in messages {
        ws.test_handle_msg(msg).unwrap();
    }
    let out = events.borrow().clone();
    drop(ws);
    out
}

fn futures_events(messages: &[&str]) -> Vec<FuturesWebsocketEvent> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let sink = events.clone();
    let mut ws = FuturesWebSockets::new(move |event| {
        sink.borrow_mut().push(event);
        Ok(())
    });
    for msg in messages {
        ws.test_handle_msg(msg).unwrap();
    }
    let out = events.borrow().clone();
    drop(ws);
    out
}

#[test]
fn spot_block_trade_and_server_shutdown_events() {
    let events = spot_events(&[
        r#"{"e":"blockTrade","E":1772506983582,"s":"BNBBTC","t":582,"p":"0.052","q":"5838","T":1772506983321,"m":true}"#,
        r#"{"e":"serverShutdown","E":1770123456789,"T":1770124000000}"#,
    ]);
    match &events[0] {
        WebsocketEvent::BlockTrade(trade) => {
            assert_eq!(trade.block_trade_id, 582);
            assert_eq!(trade.symbol, "BNBBTC");
            assert!(trade.is_buyer_maker);
        }
        other => panic!("unexpected event {:?}", other),
    }
    match &events[1] {
        WebsocketEvent::ServerShutdown(event) => {
            assert_eq!(event.shutdown_time, Some(1770124000000))
        }
        other => panic!("unexpected event {:?}", other),
    }
}

#[test]
fn user_data_stream_filter_is_part_of_the_signed_payload() {
    let filter = UserDataStreamFilter {
        event_types: vec!["executionReport".into()],
        execution_types: vec!["TRADE".into(), "CANCELED".into()],
        ..Default::default()
    };
    let request = user_data_stream_subscribe_request_with_filter(
        "my-api-key",
        "my-secret",
        0,
        1770736694138,
        "req-1",
        &filter,
    );
    let value: serde_json::Value = serde_json::from_str(&request).unwrap();
    assert_eq!(
        value["params"]["filter"],
        serde_json::json!({"e": ["executionReport"], "x": ["TRADE", "CANCELED"]})
    );
    assert_eq!(
        value["params"]["signature"],
        sign_hmac(
            "my-secret",
            r#"apiKey=my-api-key&filter={"e":["executionReport"],"x":["TRADE","CANCELED"]}&timestamp=1770736694138"#,
        )
    );

    // An empty filter is rejected by Binance, so it is left out
    let request = user_data_stream_subscribe_request_with_filter(
        "k",
        "s",
        0,
        1,
        "id",
        &UserDataStreamFilter::default(),
    );
    let value: serde_json::Value = serde_json::from_str(&request).unwrap();
    assert!(value["params"].get("filter").is_none());
    assert_eq!(
        value["params"]["signature"],
        sign_hmac("s", "apiKey=k&timestamp=1")
    );
}

#[test]
fn futures_price_v2_and_trading_schedule() {
    let mut server = Server::new();
    let price = server
        .mock("GET", "/fapi/v2/ticker/price")
        .match_query(Matcher::Exact("symbol=BTCUSDT".into()))
        .with_body(r#"{"symbol":"BTCUSDT","price":"6000.01","time":1589437530011}"#)
        .create();
    let schedule = server
        .mock("GET", "/fapi/v1/tradingSchedule")
        .with_body(
            r#"{"updateTime":1761286643918,"marketSchedules":{
            "EQUITY":{"sessions":[
              {"startTime":1761177600000,"endTime":1761206400000,"type":"OVERNIGHT"},
              {"startTime":1761206400000,"endTime":1761226200000,"type":"PRE_MARKET"}]},
            "COMMODITY":{"sessions":[
              {"startTime":1761724800000,"endTime":1761744600000,"type":"NO_TRADING"}]}}}"#,
        )
        .create();
    let market: FuturesMarket = Binance::new_with_config(None, None, &futures_config(&server));
    let ticker = market.get_price_v2("BTCUSDT").unwrap();
    assert_eq!(ticker.price, 6000.01);
    assert_eq!(ticker.time, 1589437530011);
    let trading_schedule = market.get_trading_schedule().unwrap();
    assert_eq!(
        trading_schedule.market_schedules["EQUITY"].sessions[1].session_type,
        "PRE_MARKET"
    );
    assert_eq!(trading_schedule.market_schedules.len(), 2);
    price.assert();
    schedule.assert();
}

#[test]
fn futures_tradfi_symbol() {
    let symbol: binance::futures::model::Symbol = serde_json::from_str(
        r#"{"symbol":"TSLAUSDT","pair":"TSLAUSDT","contractType":"TRADIFI_PERPETUAL",
        "deliveryDate":4133404800000,"onboardDate":1769610600000,"status":"TRADING",
        "maintMarginPercent":"2.5000","requiredMarginPercent":"5.0000","baseAsset":"TSLA",
        "quoteAsset":"USDT","marginAsset":"USDT","pricePrecision":5,"quantityPrecision":2,
        "baseAssetPrecision":8,"quotePrecision":8,"underlyingType":"EQUITY",
        "underlyingSubType":["TradFi"],"triggerProtect":"0.0300","liquidationFee":"0.015000",
        "marketTakeBound":"0.03","maxMoveOrderLimit":10000,
        "filters":[{"filterType":"MIN_NOTIONAL","notional":"5"}],
        "orderTypes":["LIMIT","MARKET"],"timeInForce":["GTC","IOC"],
        "permissionSets":["GRID","COPY"]}"#,
    )
    .unwrap();
    assert!(symbol.is_tradfi());
    assert_eq!(symbol.underlying_type.as_deref(), Some("EQUITY"));
}

#[test]
fn futures_test_order_and_batch_modify() {
    let mut server = Server::new();
    let test = server
        .mock("POST", "/fapi/v1/order/test")
        .match_query(Matcher::Regex(
            "newClientOrderId=my-id&price=40000&quantity=0.01&recvWindow=1234&side=BUY&\
             symbol=BTCUSDT&timeInForce=GTC&timestamp=\\d+&type=LIMIT&signature=.*"
                .into(),
        ))
        // What the exchange really answers: an order with every field empty
        .with_body(
            r#"{"orderId":0,"symbol":"","status":"","clientOrderId":"","price":"","origQty":"",
            "executedQty":"","timeInForce":"","type":"","reduceOnly":false,
            "closePosition":false,"side":"","stopPrice":"","priceProtect":false,
            "origType":"","updateTime":0}"#,
        )
        .create();
    let modify = server
        .mock("PUT", "/fapi/v1/batchOrders")
        .match_query(Matcher::Regex(
            "batchOrders=%5B%7B%22orderId%22%3A%2211%22%2C%22price%22%3A%2230005%22%2C\
             %22quantity%22%3A%221%22%2C%22side%22%3A%22BUY%22%2C%22symbol%22%3A%22BTCUSDT%22\
             %7D%2C%7B.*%5D&recvWindow=1234&timestamp=\\d+&signature=.*"
                .into(),
        ))
        .with_body(format!(
            r#"[{}, {{"code": -2022, "msg": "ReduceOnly Order is rejected."}}]"#,
            std::fs::read_to_string("tests/mocks/futures/account/modify_order.json").unwrap()
        ))
        .create();

    let account: FuturesAccount = Binance::new_with_config(None, None, &futures_config(&server));
    let mut order = CustomOrderRequest::new("BTCUSDT", OrderSide::Buy, FuturesOrderType::Limit);
    order.qty = Some(0.01);
    order.price = Some(40000.0);
    order.time_in_force = Some(FuturesTimeInForce::GTC);
    order.new_client_order_id = Some("my-id".into());
    account.test_order(order).unwrap();
    test.assert();

    // Conditional orders live in the Algo service and cannot be validated here
    let stop = CustomOrderRequest::new("BTCUSDT", OrderSide::Sell, FuturesOrderType::StopMarket);
    assert!(account.test_order(stop).is_err());

    let modification = |order_id| ModifyOrderRequest {
        symbol: "BTCUSDT".into(),
        side: OrderSide::Buy,
        order_id: Some(order_id),
        orig_client_order_id: None,
        quantity: 1.0,
        price: Some(30005.0),
        price_match: None,
        modify_id: None,
        reduce_only: None,
    };
    let responses = account
        .modify_batch_orders(vec![modification(11), modification(12)])
        .unwrap();
    modify.assert();
    assert!(matches!(&responses[0], BatchModifyResponse::Order(o) if o.price == 30005.0));
    assert!(matches!(
        &responses[1],
        BatchModifyResponse::Error { code: -2022, .. }
    ));
    assert!(account.modify_batch_orders(vec![]).is_err());
}

#[test]
fn futures_history_downloads() {
    let mut server = Server::new();
    let mut mocks = Vec::new();
    for kind in ["order", "trade", "income"] {
        mocks.push(
            server
                .mock("GET", format!("/fapi/v1/{}/asyn", kind).as_str())
                .match_query(Matcher::Regex(
                    "endTime=2000&recvWindow=1234&startTime=1000&timestamp=\\d+&signature=.*"
                        .into(),
                ))
                .with_body(
                    r#"{"avgCostTimestampOfLast30d":7241837,"downloadId":"546975389218332672"}"#,
                )
                .create(),
        );
        mocks.push(
            server
                .mock("GET", format!("/fapi/v1/{}/asyn/id", kind).as_str())
                .match_query(Matcher::Regex(
                    "downloadId=546975389218332672&recvWindow=1234&timestamp=\\d+&signature=.*"
                        .into(),
                ))
                .with_body(
                    r#"{"downloadId":"546975389218332672","status":"completed",
                    "url":"www.binance.com","notified":true,
                    "expirationTimestamp":1645009771000,"isExpired":null}"#,
                )
                .create(),
        );
    }
    let account: FuturesAccount = Binance::new_with_config(None, None, &futures_config(&server));
    let ids = [
        account.get_order_history_download_id(1000, 2000).unwrap(),
        account.get_trade_history_download_id(1000, 2000).unwrap(),
        account.get_income_history_download_id(1000, 2000).unwrap(),
    ];
    for id in &ids {
        assert_eq!(id.download_id.as_deref(), Some("546975389218332672"));
    }
    let id = "546975389218332672";
    let links = [
        account.get_order_history_download_link(id).unwrap(),
        account.get_trade_history_download_link(id).unwrap(),
        account.get_income_history_download_link(id).unwrap(),
    ];
    for link in &links {
        assert_eq!(link.status.as_deref(), Some("completed"));
        assert_eq!(link.url.as_deref(), Some("www.binance.com"));
    }
    for mock in mocks {
        mock.assert();
    }

    // The demo exchange answers nulls
    let empty: binance::futures::model::DownloadId =
        serde_json::from_str(r#"{"avgCostTimestampOfLast30d":null,"downloadId":null}"#).unwrap();
    assert!(empty.download_id.is_none());
}

#[test]
fn futures_convert() {
    let mut server = Server::new();
    let pairs = server
        .mock("GET", "/fapi/v1/convert/exchangeInfo")
        .match_query(Matcher::Exact("fromAsset=BTC&toAsset=USDT".into()))
        .with_body(
            r#"[{"fromAsset":"BTC","toAsset":"USDT","fromAssetMinAmount":"0.0004",
            "fromAssetMaxAmount":"50","toAssetMinAmount":"20","toAssetMaxAmount":"2500000"}]"#,
        )
        .create();
    let quote = server
        .mock("POST", "/fapi/v1/convert/getQuote")
        .match_query(Matcher::Regex(
            "fromAmount=0.1&fromAsset=BTC&recvWindow=1234&timestamp=\\d+&toAsset=USDT&\
             validTime=30s&signature=.*"
                .into(),
        ))
        .with_body(
            r#"{"quoteId":"12415572564","ratio":"38163.7","inverseRatio":"0.0000262",
            "validTimestamp":1623319461670,"toAmount":"3816.37","fromAmount":"0.1"}"#,
        )
        .create();
    let accept = server
        .mock("POST", "/fapi/v1/convert/acceptQuote")
        .match_query(Matcher::Regex(
            "quoteId=12415572564&recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body(r#"{"orderId":"933256278426274426","createTime":1623381330472,"orderStatus":"PROCESS"}"#)
        .create();
    let status = server
        .mock("GET", "/fapi/v1/convert/orderStatus")
        .match_query(Matcher::Regex(
            "orderId=933256278426274426&recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body(
            r#"{"orderId":933256278426274426,"orderStatus":"SUCCESS","fromAsset":"BTC",
            "fromAmount":"0.00054414","toAsset":"USDT","toAmount":"20","ratio":"36755",
            "inverseRatio":"0.00002721","createTime":1623381330472}"#,
        )
        .create();

    let account: FuturesAccount = Binance::new_with_config(None, None, &futures_config(&server));
    let convert_pairs = account
        .get_convert_pairs("BTC".to_string(), "USDT".to_string())
        .unwrap();
    assert_eq!(convert_pairs[0].to_asset_max_amount, 2500000.0);
    let convert_quote = account
        .get_convert_quote("BTC", "USDT", 0.1, None, "30s".to_string())
        .unwrap();
    assert_eq!(convert_quote.to_amount, 3816.37);
    let accepted = account
        .accept_convert_quote(convert_quote.quote_id)
        .unwrap();
    assert_eq!(accepted.order_id, 933256278426274426);
    let order = account
        .get_convert_order_status(accepted.order_id.to_string(), None)
        .unwrap();
    assert_eq!(order.order_status, "SUCCESS");
    assert_eq!(order.order_id, 933256278426274426);
    pairs.assert();
    quote.assert();
    accept.assert();
    status.assert();
}

#[test]
fn futures_pm_account_info_and_tradfi_agreement() {
    let mut server = Server::new();
    let pm = server
        .mock("GET", "/fapi/v1/pmAccountInfo")
        .match_query(Matcher::Regex(
            "asset=USDT&recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body(
            r#"{"maxWithdrawAmountUSD":"1627523.32459208","asset":"USDT","maxWithdrawAmount":"1627523.32459208"}"#,
        )
        .create();
    let agreement = server
        .mock("POST", "/fapi/v1/stock/contract")
        .match_query(Matcher::Regex(
            "recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body(r#"{"code":200,"msg":"success"}"#)
        .create();
    let account: FuturesAccount = Binance::new_with_config(None, None, &futures_config(&server));
    let info = account.get_pm_account_info("USDT").unwrap();
    assert_eq!(info.max_withdraw_amount_usd, 1627523.32459208);
    let signed = account.sign_tradfi_perps_agreement().unwrap();
    assert_eq!(signed.code, 200);
    pm.assert();
    agreement.assert();
}

#[test]
fn futures_new_stream_events() {
    let events = futures_events(&[
        r#"{"e":"compositeIndex","E":1602310596000,"s":"DEFIUSDT","p":"554.41604065","C":"baseAsset",
            "c":[{"b":"BAL","q":"USDT","w":"1.04884844","W":"0.01457800","i":"24.33521021"}]}"#,
        r#"{"e":"contractInfo","E":1669356423908,"s":"IOTAUSDT","ps":"IOTAUSDT","ct":"PERPETUAL",
            "dt":4133404800000,"ot":1569398400000,"cs":"TRADING",
            "bks":[{"bs":1,"bnf":0,"bnc":5000,"mmr":0.01,"cf":0,"mi":21,"ma":50}]}"#,
        r#"[{"e":"assetIndexUpdate","E":1686749230000,"s":"ADAUSD","i":"0.27462452","b":"0.10000000",
            "a":"0.10000000","B":"0.24716207","A":"0.30208698","q":"0.05000000","g":"0.05000000",
            "Q":"0.26089330","G":"0.28835575"}]"#,
        r#"{"e":"EquityUpdate","E":1765244143062,"t":1765242000000,"T":1765270800000,"S":"OVERNIGHT"}"#,
        r#"{"e":"CONDITIONAL_ORDER_TRIGGER_REJECT","E":1685517224945,"T":1685517224955,
            "or":{"s":"ETHUSDT","i":155618472834,"r":"Due to the order could not be filled immediately, the FOK order has been rejected."}}"#,
        r#"{"e":"STRATEGY_UPDATE","T":1669261797627,"E":1669261797628,
            "su":{"si":176054594,"st":"GRID","ss":"NEW","s":"BTCUSDT","ut":1669261797627,"c":8007}}"#,
        r#"{"e":"GRID_UPDATE","T":1669262908216,"E":1669262908218,
            "gu":{"si":176057039,"st":"GRID","ss":"WORKING","s":"BTCUSDT","r":"-0.00300716",
            "up":"16720","uq":"-0.001","uf":"-0.00300716","mp":"0.0","ut":1669262908197}}"#,
        r#"{"e":"ALGO_UPDATE","T":1750515742297,"E":1750515742303,"o":{"caid":"c1","aid":2148719,
            "at":"CONDITIONAL","o":"TAKE_PROFIT","s":"BNBUSDT","S":"SELL","ps":"BOTH","f":"GTC",
            "q":"0.01","X":"NEW","spt":"ChaseRatio","spv":"0.01","splv":"0.02"}}"#,
    ]);
    assert_eq!(events.len(), 8);
    assert!(
        matches!(&events[0], FuturesWebsocketEvent::CompositeIndex(e)
        if e.composition[0].base_asset == "BAL")
    );
    assert!(matches!(&events[1], FuturesWebsocketEvent::ContractInfo(e)
        if e.brackets[0].max_leverage == 50 && e.contract_status == "TRADING"));
    assert!(matches!(&events[2], FuturesWebsocketEvent::AssetIndexAll(e)
        if e[0].symbol == "ADAUSD"));
    assert!(
        matches!(&events[3], FuturesWebsocketEvent::TradingSession(e)
        if e.session_type == "OVERNIGHT" && e.event_type == "EquityUpdate")
    );
    assert!(
        matches!(&events[4], FuturesWebsocketEvent::ConditionalOrderTriggerReject(e)
        if e.order_reject.order_id == 155618472834)
    );
    assert!(
        matches!(&events[5], FuturesWebsocketEvent::StrategyUpdate(e)
        if e.strategy.op_code == 8007)
    );
    assert!(matches!(&events[6], FuturesWebsocketEvent::GridUpdate(e)
        if e.grid.strategy_status == "WORKING"));
    assert!(matches!(&events[7], FuturesWebsocketEvent::AlgoUpdate(e)
        if e.algo_order.sub_price_type.as_deref() == Some("ChaseRatio")));
}

#[test]
fn futures_routes_of_new_streams() {
    for (stream, route) in [
        ("btcusdt@rpiDepth@500ms", FuturesStreamRoute::Public),
        ("!contractInfo", FuturesStreamRoute::Market),
        ("!assetIndex@arr", FuturesStreamRoute::Market),
        ("tradingSession", FuturesStreamRoute::Market),
        ("defiusdt@compositeIndex", FuturesStreamRoute::Market),
    ] {
        assert_eq!(FuturesStreamRoute::for_stream(stream), route, "{}", stream);
    }
}
