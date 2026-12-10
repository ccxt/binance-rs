use binance::account::Account;
use binance::api::Binance;
use binance::config::Config;
use binance::signer::KeyType;

fn main() {
    let api_key = std::env::var("BINANCE_APIKEY").expect("BINANCE_APIKEY is not set");
    let key_path = std::env::var("BINANCE_RSA_KEY").expect("BINANCE_RSA_KEY is not set");
    let private_key_pem = std::fs::read_to_string(key_path).expect("cannot read the private key");

    let config = Config::demo().set_key_type(KeyType::Rsa);
    let account: Account = Binance::new_with_config(Some(api_key), Some(private_key_pem), &config);

    match account.get_account() {
        Ok(account) => {
            for balance in account.balances.iter().filter(|b| b.free != "0.00000000") {
                println!(
                    "{}: {} free, {} locked",
                    balance.asset, balance.free, balance.locked
                );
            }
        }
        Err(e) => println!("Error: {}", e),
    }

    match account.get_open_orders("BTCUSDT") {
        Ok(orders) => println!("{} open BTCUSDT orders", orders.len()),
        Err(e) => println!("Error: {}", e),
    }
}
