use binance::account::Account;
use binance::api::Binance;
use binance::config::Config;
use binance::signer::KeyType;
use binance::websockets::{WebSockets, WebsocketEvent};
use std::sync::atomic::AtomicBool;

fn main() {
    let api_key = std::env::var("BINANCE_APIKEY").expect("BINANCE_APIKEY is not set");
    let key_path = std::env::var("BINANCE_ED25519_KEY").expect("BINANCE_ED25519_KEY is not set");
    let private_key_pem = std::fs::read_to_string(key_path).expect("cannot read the private key");

    let config = Config::demo().set_key_type(KeyType::Ed25519);
    let account: Account = Binance::new_with_config(
        Some(api_key.clone()),
        Some(private_key_pem.clone()),
        &config,
    );

    match account.get_account() {
        Ok(account) => println!("Account type: {:?}", account.account_type),
        Err(e) => println!("Error: {}", e),
    }

    let keep_running = AtomicBool::new(true);
    let mut web_socket = WebSockets::new(|event: WebsocketEvent| {
        match event {
            WebsocketEvent::OrderTrade(report) => {
                println!(
                    "{} {} {}",
                    report.symbol, report.side, report.execution_type
                );
            }
            WebsocketEvent::OutboundAccountPosition(position) => {
                println!("{} balances updated", position.balances.len());
            }
            _ => (),
        }
        Ok(())
    });

    if let Err(e) = web_socket.connect_user_data_stream(&api_key, &private_key_pem, &config) {
        println!("Error: {}", e);
        return;
    }
    if let Err(e) = web_socket.event_loop(&keep_running) {
        println!("Error: {}", e);
    }
}
