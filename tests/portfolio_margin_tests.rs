use binance::account::{OrderSide, OrderType as SpotOrderType, TimeInForce as SpotTimeInForce};
use binance::api::Binance;
use binance::config::Config;
use binance::futures::account::{CustomOrderRequest, ModifyOrderRequest, OrderType, TimeInForce};
use binance::portfolio_margin::account::{
    BnbTransferSide, MarginOcoRequest, MarginOrderRequest, PortfolioMargin, SideEffectType,
};
use float_cmp::approx_eq;
use mockito::{Matcher, Server, ServerGuard};

fn client(server: &ServerGuard) -> PortfolioMargin {
    let config = Config::default()
        .set_portfolio_margin_rest_api_endpoint(server.url())
        .set_recv_window(1234);
    Binance::new_with_config(Some("k".into()), Some("s".into()), &config)
}

#[test]
fn config_points_at_papi() {
    assert_eq!(
        Config::default().portfolio_margin_rest_api_endpoint,
        "https://papi.binance.com"
    );
    assert_eq!(
        Config::testnet().portfolio_margin_rest_api_endpoint,
        "https://testnet.binancefuture.com"
    );
}

#[test]
fn account_and_balance() {
    let mut server = Server::new();
    let m1 = server
        .mock("GET", "/papi/v1/account")
        .match_query(Matcher::Regex(
            "recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/account.json")
        .create();
    let m2 = server
        .mock("GET", "/papi/v1/balance")
        .match_query(Matcher::Regex(
            "^recvWindow=1234&timestamp=\\d+&signature=.*".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/balance.json")
        .create();
    let m3 = server
        .mock("GET", "/papi/v1/um/positionRisk")
        .match_query(Matcher::Regex(
            "recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/um_position_risk.json")
        .create();
    let m4 = server
        .mock("GET", "/papi/v1/margin/maxBorrowable")
        .match_query(Matcher::Regex(
            "asset=BTC&recvWindow=1234&timestamp=\\d+".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/max_borrowable.json")
        .create();
    let m5 = server
        .mock("POST", "/papi/v1/marginLoan")
        .match_query(Matcher::Regex(
            "amount=0.5&asset=BTC&recvWindow=1234&timestamp=\\d+".into(),
        ))
        .with_body(r#"{"tranId": 100000001}"#)
        .create();
    let m6 = server
        .mock("POST", "/papi/v1/bnb-transfer")
        .match_query(Matcher::Regex(
            "amount=1&recvWindow=1234&timestamp=\\d+&transferSide=TO_UM".into(),
        ))
        .with_body(r#"{"tranId": 100000002}"#)
        .create();
    let m7 = server
        .mock("POST", "/papi/v1/um/leverage")
        .match_query(Matcher::Regex(
            "leverage=5&recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+".into(),
        ))
        .with_body(r#"{"leverage": 5, "maxNotionalValue": "1000000", "symbol": "BTCUSDT"}"#)
        .create();

    let pm = client(&server);
    let account = pm.account_information().unwrap();
    assert_eq!(account.account_status, "NORMAL");
    assert!(approx_eq!(f64, account.uni_mmr, 5167.92171923, ulps = 2));

    let balances = pm.account_balance().unwrap();
    assert_eq!(balances[0].asset, "USDT");
    assert!(approx_eq!(
        f64,
        balances[0].cross_margin_borrowed,
        10.0,
        ulps = 2
    ));
    assert_eq!(balances[0].negative_balance, Some(0.0));

    let positions = pm.um_position_risk(Some("BTCUSDT".to_string())).unwrap();
    assert_eq!(positions[0].leverage, "10");
    assert_eq!(positions[0].max_notional_value, Some(20000000.0));

    let max = pm.margin_max_borrowable("BTC").unwrap();
    assert!(approx_eq!(f64, max.borrow_limit, 60.0, ulps = 2));
    assert_eq!(pm.margin_borrow("BTC", 0.5).unwrap().tran_id, 100000001);
    assert_eq!(
        pm.bnb_transfer(1.0, BnbTransferSide::ToUm).unwrap().tran_id,
        100000002
    );
    assert_eq!(pm.change_um_leverage("BTCUSDT", 5).unwrap().leverage, 5);

    for m in [m1, m2, m3, m4, m5, m6, m7] {
        m.assert();
    }
}

#[test]
fn um_orders() {
    let mut server = Server::new();
    let m1 = server
        .mock("POST", "/papi/v1/um/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("symbol".into(), "BTCUSDT".into()),
            Matcher::UrlEncoded("side".into(), "SELL".into()),
            Matcher::UrlEncoded("type".into(), "LIMIT".into()),
            Matcher::UrlEncoded("quantity".into(), "10".into()),
            Matcher::UrlEncoded("price".into(), "30000".into()),
            Matcher::UrlEncoded("timeInForce".into(), "GTC".into()),
            Matcher::Regex(r"newClientOrderId=x-cvBPrNm9[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/um_order.json")
        .create();
    let m2 = server
        .mock("PUT", "/papi/v1/um/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("orderId".into(), "22542179".into()),
            Matcher::UrlEncoded("quantity".into(), "11".into()),
            Matcher::UrlEncoded("price".into(), "30100".into()),
            Matcher::UrlEncoded("side".into(), "SELL".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/um_order.json")
        .create();
    let m3 = server
        .mock("GET", "/papi/v1/um/order")
        .match_query(Matcher::Regex(
            "orderId=1917641&recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/um_query_order.json")
        .create();
    let m4 = server
        .mock("DELETE", "/papi/v1/um/order")
        .match_query(Matcher::Regex(
            "origClientOrderId=testOrder&recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/um_order.json")
        .create();
    let m5 = server
        .mock("DELETE", "/papi/v1/um/allOpenOrders")
        .match_query(Matcher::Regex(
            "recvWindow=1234&symbol=BTCUSDT&timestamp=\\d+".into(),
        ))
        .with_body(r#"{"code": 200, "msg": "The operation of cancel all open order is done."}"#)
        .create();
    let m6 = server
        .mock("POST", "/papi/v1/um/algo/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("algoType".into(), "CONDITIONAL".into()),
            Matcher::UrlEncoded("type".into(), "STOP_MARKET".into()),
            Matcher::UrlEncoded("triggerPrice".into(), "40000".into()),
            Matcher::UrlEncoded("reduceOnly".into(), "TRUE".into()),
            Matcher::Regex(r"clientAlgoId=x-cvBPrNm9[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/um_algo_order.json")
        .create();
    let m7 = server
        .mock("DELETE", "/papi/v1/um/algo/order")
        .match_query(Matcher::Regex(
            "algoId=2146760&recvWindow=1234&timestamp=\\d+".into(),
        ))
        .with_body(r#"{"complete": true}"#)
        .create();

    let pm = client(&server);

    let mut limit = CustomOrderRequest::new("BTCUSDT", OrderSide::Sell, OrderType::Limit);
    limit.qty = Some(10.0);
    limit.price = Some(30000.0);
    limit.time_in_force = Some(TimeInForce::GTC);
    let order = pm.um_order(limit).unwrap();
    assert_eq!(order.order_id, 22542179);
    assert_eq!(order.cum_qty, Some(0.0));
    assert_eq!(order.avg_price, None);
    assert_eq!(order.price_match.as_deref(), Some("NONE"));

    let mut stop = CustomOrderRequest::new("BTCUSDT", OrderSide::Sell, OrderType::StopMarket);
    stop.stop_price = Some(40000.0);
    assert!(
        pm.um_order(stop.clone()).is_err(),
        "conditional orders are refused by um_order"
    );

    pm.modify_um_order(ModifyOrderRequest {
        symbol: "BTCUSDT".into(),
        side: OrderSide::Sell,
        order_id: Some(22542179),
        orig_client_order_id: None,
        quantity: 11.0,
        price: Some(30100.0),
        price_match: None,
        modify_id: None,
        reduce_only: None,
    })
    .unwrap();

    let queried = pm.um_order_status("BTCUSDT", 1917641, None).unwrap();
    assert_eq!(queried.avg_price, Some(0.0));
    assert_eq!(queried.orig_type.as_deref(), Some("LIMIT"));
    assert_eq!(queried.time, Some(1579276756075));

    pm.cancel_um_order("BTCUSDT", None, Some("testOrder".to_string()))
        .unwrap();
    assert_eq!(pm.cancel_all_um_open_orders("BTCUSDT").unwrap().code, 200);

    stop.qty = Some(0.001);
    stop.reduce_only = Some(true);
    let algo = pm.um_algo_order(stop).unwrap();
    assert_eq!(algo.algo_id, 2146760);
    assert_eq!(algo.order_type, "STOP_MARKET");
    assert!(pm.cancel_um_algo_order(2146760, None).unwrap().complete);

    for m in [m1, m2, m3, m4, m5, m6, m7] {
        m.assert();
    }
}

#[test]
fn cm_orders() {
    let mut server = Server::new();
    let m1 = server
        .mock("POST", "/papi/v1/cm/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("symbol".into(), "BTCUSD_200925".into()),
            Matcher::UrlEncoded("type".into(), "LIMIT".into()),
            Matcher::Regex(r"newClientOrderId=x-cvBPrNm9[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/cm_order.json")
        .create();
    let m2 = server
        .mock("POST", "/papi/v1/cm/conditional/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("symbol".into(), "BTCUSD_200925".into()),
            Matcher::UrlEncoded("strategyType".into(), "TRAILING_STOP_MARKET".into()),
            Matcher::UrlEncoded("activationPrice".into(), "9020".into()),
            Matcher::UrlEncoded("callbackRate".into(), "0.3".into()),
            Matcher::UrlEncoded("quantity".into(), "10".into()),
            Matcher::Regex(r"newClientStrategyId=x-cvBPrNm9[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/cm_conditional_order.json")
        .create();
    let m3 = server
        .mock("GET", "/papi/v1/cm/openOrders")
        .match_query(Matcher::Regex(
            "pair=BTCUSD&recvWindow=1234&timestamp=\\d+".into(),
        ))
        .with_body("[]")
        .create();

    let pm = client(&server);
    let mut limit = CustomOrderRequest::new("BTCUSD_200925", OrderSide::Sell, OrderType::Limit);
    limit.qty = Some(10.0);
    limit.price = Some(9000.0);
    limit.time_in_force = Some(TimeInForce::GTC);
    let order = pm.cm_order(limit).unwrap();
    assert_eq!(order.pair.as_deref(), Some("BTCUSD"));

    let mut trailing = CustomOrderRequest::new(
        "BTCUSD_200925",
        OrderSide::Buy,
        OrderType::TrailingStopMarket,
    );
    trailing.qty = Some(10.0);
    trailing.activation_price = Some(9020.0);
    trailing.callback_rate = Some(0.3);
    let conditional = pm.cm_conditional_order(trailing).unwrap();
    assert_eq!(conditional.strategy_id, 123445);
    assert_eq!(conditional.strategy_type, "TRAILING_STOP_MARKET");
    assert_eq!(conditional.activate_price, Some(9020.0));

    assert!(
        pm.cm_open_orders(None, Some("BTCUSD".to_string()))
            .unwrap()
            .is_empty()
    );

    for m in [m1, m2, m3] {
        m.assert();
    }
}

#[test]
fn margin_orders() {
    let mut server = Server::new();
    let m1 = server
        .mock("POST", "/papi/v1/margin/order")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("symbol".into(), "BTCUSDT".into()),
            Matcher::UrlEncoded("side".into(), "SELL".into()),
            Matcher::UrlEncoded("type".into(), "MARKET".into()),
            Matcher::UrlEncoded("quantity".into(), "10".into()),
            Matcher::UrlEncoded("sideEffectType".into(), "MARGIN_BUY".into()),
            Matcher::UrlEncoded("autoRepayAtCancel".into(), "true".into()),
            Matcher::Regex(r"newClientOrderId=x-TKT5PX2F[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/margin_order.json")
        .create();
    let m2 = server
        .mock("POST", "/papi/v1/margin/order/oco")
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("symbol".into(), "LTCBTC".into()),
            Matcher::UrlEncoded("side".into(), "BUY".into()),
            Matcher::UrlEncoded("quantity".into(), "0.624363".into()),
            Matcher::UrlEncoded("price".into(), "0.036435".into()),
            Matcher::UrlEncoded("stopPrice".into(), "0.960664".into()),
            Matcher::UrlEncoded("stopLimitPrice".into(), "0.97".into()),
            Matcher::UrlEncoded("stopLimitTimeInForce".into(), "GTC".into()),
            Matcher::Regex(r"limitClientOrderId=x-TKT5PX2F[A-Za-z0-9]+".into()),
            Matcher::Regex(r"stopClientOrderId=x-TKT5PX2F[A-Za-z0-9]+".into()),
        ]))
        .with_body_from_file("tests/mocks/portfolio_margin/margin_oco.json")
        .create();
    let m3 = server
        .mock("DELETE", "/papi/v1/margin/orderList")
        .match_query(Matcher::Regex(
            "orderListId=0&recvWindow=1234&symbol=LTCBTC&timestamp=\\d+".into(),
        ))
        .with_body_from_file("tests/mocks/portfolio_margin/margin_oco.json")
        .create();

    let pm = client(&server);
    let mut req = MarginOrderRequest::new("BTCUSDT", OrderSide::Sell, SpotOrderType::Market);
    req.quantity = Some(10.0);
    req.side_effect_type = Some(SideEffectType::MarginBuy);
    req.auto_repay_at_cancel = Some(true);
    let order = pm.margin_order(req).unwrap();
    assert_eq!(order.status, "FILLED");
    assert_eq!(order.margin_buy_borrow_asset.as_deref(), Some("BTC"));
    assert_eq!(order.fills.unwrap().len(), 2);

    let oco = pm
        .margin_oco_order(MarginOcoRequest {
            symbol: "LTCBTC".into(),
            side: OrderSide::Buy,
            quantity: 0.624363,
            price: 0.036435,
            stop_price: 0.960664,
            stop_limit_price: Some(0.97),
            stop_limit_time_in_force: Some(SpotTimeInForce::GTC),
            list_client_order_id: None,
            limit_client_order_id: None,
            stop_client_order_id: None,
            limit_iceberg_qty: None,
            stop_iceberg_qty: None,
            new_order_resp_type: None,
            side_effect_type: None,
        })
        .unwrap();
    assert_eq!(oco.orders.len(), 2);
    let reports = oco.order_reports.unwrap();
    assert_eq!(reports[0].type_name, "STOP_LOSS");
    assert_eq!(reports[0].stop_price, Some(0.960664));

    pm.cancel_margin_oco("LTCBTC", 0, None).unwrap();

    for m in [m1, m2, m3] {
        m.assert();
    }
}

#[test]
fn margin_orders_request_a_full_response_when_ack_is_the_default() {
    for (order_type, requested, sent) in [
        (SpotOrderType::StopLoss, None, Some("FULL")),
        (SpotOrderType::StopLossLimit, None, Some("FULL")),
        (SpotOrderType::TakeProfit, None, Some("FULL")),
        (SpotOrderType::TakeProfitLimit, None, Some("FULL")),
        (SpotOrderType::LimitMaker, None, Some("FULL")),
        // An explicit choice wins, and `LIMIT`/`MARKET` already default to `FULL`.
        (SpotOrderType::StopLossLimit, Some("RESULT"), Some("RESULT")),
        (SpotOrderType::Limit, None, None),
        (SpotOrderType::Market, None, None),
    ] {
        let mut server = Server::new();
        let mock = server
            .mock("POST", "/papi/v1/margin/order")
            .match_query(Matcher::Any)
            .match_request(move |request| {
                let query = request.path_and_query();
                match sent {
                    Some(value) => query.contains(&format!("newOrderRespType={}&", value)),
                    None => !query.contains("newOrderRespType"),
                }
            })
            .with_body_from_file("tests/mocks/portfolio_margin/margin_order.json")
            .create();
        let mut req = MarginOrderRequest::new("BTCUSDT", OrderSide::Sell, order_type);
        req.quantity = Some(10.0);
        req.new_order_resp_type = requested.map(Into::into);
        client(&server).margin_order(req).unwrap();
        mock.assert();
    }
}
