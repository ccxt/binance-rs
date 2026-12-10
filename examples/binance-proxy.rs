use binance::api::Binance;
use binance::config::Config;
use binance::futures::market::FuturesMarket;
use binance::market::Market;

fn main() {
    let proxy =
        std::env::var("BINANCE_PROXY").unwrap_or_else(|_| "http://127.0.0.1:8080".to_string());

    let config = Config::default().set_proxy(proxy);

    let market: Market = Binance::new_with_config(None, None, &config);
    match market.get_price("BTCUSDT") {
        Ok(price) => println!("Spot BTCUSDT: {}", price.price),
        Err(e) => println!("Error: {}", e),
    }

    let futures: FuturesMarket = Binance::new_with_config(None, None, &config);
    match futures.get_price("BTCUSDT") {
        Ok(price) => println!("Futures BTCUSDT: {}", price.price),
        Err(e) => println!("Error: {}", e),
    }
}
