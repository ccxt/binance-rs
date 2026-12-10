use binance::api::Binance;
use binance::config::Config;
use binance::market::Market;

#[test]
fn proxy_setting_is_applied_to_rest_requests() {
    let config = Config::default().set_proxy("http://127.0.0.1:1");
    assert_eq!(config.proxy.as_deref(), Some("http://127.0.0.1:1"));

    // Nothing listens on port 1: the request must fail through the proxy, not reach Binance.
    let market: Market = Binance::new_with_config(None, None, &config);
    let err = market.get_price("BTCUSDT").unwrap_err();
    let text = err.to_string().to_lowercase();
    assert!(
        text.contains("proxy") || text.contains("connect") || text.contains("connection"),
        "{}",
        err
    );
}

#[test]
fn unusable_proxy_url_does_not_panic() {
    let config = Config::default().set_proxy("not a url");
    let _market: Market = Binance::new_with_config(None, None, &config);
}
