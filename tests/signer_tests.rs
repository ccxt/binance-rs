//! RSA / Ed25519 request signing and custom headers.
//!
//! The PEM files under `tests/mocks/keys` are throwaway keys generated for these tests.

use binance::account::Account;
use binance::api::Binance;
use binance::config::Config;
use binance::futures::market::FuturesMarket;
use binance::market::Market;
use binance::signer::{KeyType, Signer};
use binance::util::percent_encode;
use binance::websockets::{user_data_stream_subscribe_request_with_signer, UserDataStreamFilter};
use mockito::{Matcher, Server};

const PAYLOAD: &str = "recvWindow=1234&symbol=BTCUSDT&timestamp=1";
// Reference signatures of PAYLOAD produced with openssl:
//   openssl dgst -sha256 -sign test_rsa_private.pem | base64
//   openssl pkeyutl -sign -inkey test_ed25519_private.pem -rawin | base64
const RSA_SIGNATURE: &str = "fCDCYejM17jcLQXoqtceZag0ax+65LpoFVAg5A3sYZK2EKBK0b+b43lVnbfHmK3XRUPBy77Htl5UKkvZvUbxmI3As83i6/+m0fk6pVi5InYWASW4pDZo70zMRrmSocyL0yP/2JNMaTRDsl9KDEISblrX2ROc2kwV6gzlKA5EQSKA25ZPLjmN7yE6be3JQW4Hr1Cg1HFAn43DpqxYTTj6c2ChtKdLiSqO3pfPDgNMcCAHYY+W6cfv/zlR3SgRTccNC6GzzR/rEFe+DMlf4biR0V6FMXLqyBADscc+E6/bBzwux3nXZYSkF0hix9KBT6b11/D1bYtkmy76+Wva1BiF5g==";
const ED25519_SIGNATURE: &str =
    "aRB8pEbcfFTLnPcvX/GU8IUNBhcoxCS9WxD6H1EIUNWAQBf+nPmNZy17WjuHk/Hd07OFpTaLrUcOPe/FlenRDA==";

fn pem(name: &str) -> String {
    std::fs::read_to_string(format!("tests/mocks/keys/{}", name)).unwrap()
}

#[test]
fn rsa_signature_matches_openssl() {
    let signer = Signer::new(KeyType::Rsa, &pem("test_rsa_private.pem"));
    assert_eq!(signer.key_type(), Some(KeyType::Rsa));
    assert_eq!(signer.sign(PAYLOAD).unwrap(), RSA_SIGNATURE);
}

#[test]
fn ed25519_signature_matches_openssl() {
    let signer = Signer::new(KeyType::Ed25519, &pem("test_ed25519_private.pem"));
    assert_eq!(signer.key_type(), Some(KeyType::Ed25519));
    assert_eq!(signer.sign(PAYLOAD).unwrap(), ED25519_SIGNATURE);
}

#[test]
fn hmac_signer_is_the_default_and_hex_encoded() {
    let signer = Signer::new(KeyType::Hmac, "secret");
    assert_eq!(
        signer.sign(PAYLOAD).unwrap(),
        binance::util::sign_hmac("secret", PAYLOAD)
    );
    assert_eq!(Config::default().key_type, KeyType::Hmac);
}

#[test]
fn invalid_key_fails_at_signing_time_not_construction() {
    let signer = Signer::new(KeyType::Ed25519, "not a pem");
    assert_eq!(signer.key_type(), None);
    let err = signer.sign(PAYLOAD).unwrap_err();
    assert!(err.to_string().contains("Ed25519"), "{}", err);

    // The client is still constructed; the signed call reports the key problem.
    let config = Config::default().set_key_type(KeyType::Rsa);
    let account: Account =
        Binance::new_with_config(Some("k".into()), Some("garbage".into()), &config);
    let err = account.get_account().unwrap_err();
    assert!(err.to_string().contains("RSA"), "{}", err);
}

#[test]
fn rest_requests_send_the_base64_signature_percent_encoded() {
    let mut server = Server::new();
    // Deterministic signatures: fix every signed parameter except the timestamp, then
    // check the signature is base64 and percent-encoded (`+`, `/`, `=` never appear raw).
    let mock = server
        .mock("GET", "/api/v3/account")
        .match_header("x-mbx-apikey", "my-key")
        .match_query(Matcher::Regex(
            r"^recvWindow=1234&timestamp=\d+&signature=[A-Za-z0-9%]+$".into(),
        ))
        .with_body_from_file("tests/mocks/account/get_account.json")
        .create();
    let config = Config::default()
        .set_rest_api_endpoint(server.url())
        .set_recv_window(1234)
        .set_key_type(KeyType::Ed25519);
    let account: Account = Binance::new_with_config(
        Some("my-key".into()),
        Some(pem("test_ed25519_private.pem")),
        &config,
    );
    account.get_account().unwrap();
    mock.assert();

    // Percent-encoding of a base64 signature keeps `=` and `+` out of the query string
    assert!(!percent_encode(ED25519_SIGNATURE).contains('='));
    assert!(percent_encode(ED25519_SIGNATURE).ends_with("%3D%3D"));
}

#[test]
fn ws_api_subscription_can_be_signed_with_ed25519() {
    let signer = Signer::new(KeyType::Ed25519, &pem("test_ed25519_private.pem"));
    let request = user_data_stream_subscribe_request_with_signer(
        "k",
        &signer,
        0,
        1,
        "id",
        &UserDataStreamFilter::default(),
    )
    .unwrap();
    let value: serde_json::Value = serde_json::from_str(&request).unwrap();
    // payload is `apiKey=k&timestamp=1`, signature stays raw base64 in JSON
    let expected = signer.sign("apiKey=k&timestamp=1").unwrap();
    assert_eq!(value["params"]["signature"], expected);
    assert!(expected.ends_with("=="));
}

#[test]
fn custom_headers_are_sent_on_every_request() {
    let mut server = Server::new();
    let public = server
        .mock("GET", "/api/v3/ticker/price")
        .match_header("x-mbx-time-unit", "MICROSECOND")
        .match_header("x-custom", "1")
        .match_query(Matcher::Any)
        .with_body(r#"{"symbol":"BTCUSDT","price":"1.0"}"#)
        .create();
    let signed = server
        .mock("GET", "/api/v3/account")
        .match_header("x-mbx-time-unit", "MICROSECOND")
        .match_header("x-mbx-apikey", "k")
        .match_query(Matcher::Any)
        .with_body_from_file("tests/mocks/account/get_account.json")
        .create();
    let futures = server
        .mock("GET", "/fapi/v1/ticker/price")
        .match_header("x-mbx-time-unit", "MICROSECOND")
        .match_query(Matcher::Any)
        .with_body(r#"{"symbol":"BTCUSDT","price":"1.0"}"#)
        .create();

    let config = Config::default()
        .set_rest_api_endpoint(server.url())
        .set_futures_rest_api_endpoint(server.url())
        .set_header("X-MBX-TIME-UNIT", "MILLISECOND")
        .set_header("x-mbx-time-unit", "MICROSECOND") // replaces, case-insensitive
        .set_header("X-Custom", "1");
    assert_eq!(config.headers.len(), 2);

    let market: Market = Binance::new_with_config(None, None, &config);
    market.get_price("BTCUSDT").unwrap();
    let account: Account = Binance::new_with_config(Some("k".into()), Some("s".into()), &config);
    account.get_account().unwrap();
    let fmarket: FuturesMarket = Binance::new_with_config(None, None, &config);
    fmarket.get_price("BTCUSDT").unwrap();

    public.assert();
    signed.assert();
    futures.assert();
}
