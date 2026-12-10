use binance::account::Account;
use binance::api::Binance;
use binance::config::Config;
use binance::market::Market;

fn main() {
    let api_key = std::env::var("BINANCE_APIKEY").ok();
    let secret_key = std::env::var("BINANCE_SECRET").ok();

    let config = Config::demo()
        .set_header("X-MBX-TIME-UNIT", "MICROSECOND")
        .set_header("X-My-Header", "binance-rs");

    let market: Market = Binance::new_with_config(None, None, &config);
    match market.get_price("BTCUSDT") {
        Ok(price) => println!("BTCUSDT price: {}", price.price),
        Err(e) => println!("Error: {}", e),
    }

    let account: Account = Binance::new_with_config(api_key, secret_key, &config);
    match account.get_account() {
        Ok(account) => println!(
            "Account update time (microseconds): {:?}",
            account.update_time
        ),
        Err(e) => println!("Error: {}", e),
    }
}
