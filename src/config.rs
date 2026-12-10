use crate::signer::KeyType;

#[derive(Clone, Debug)]
pub struct Config {
    pub rest_api_endpoint: String,
    pub ws_endpoint: String,
    /// Spot WebSocket API endpoint (`wss://ws-api.binance.com:443/ws-api/v3`).
    ///
    /// Used for user data stream subscriptions, which replaced the retired
    /// `listenKey` based `/api/v3/userDataStream` endpoints.
    pub ws_api_endpoint: String,

    pub futures_rest_api_endpoint: String,
    pub futures_ws_endpoint: String,

    /// Portfolio Margin REST endpoint (`https://papi.binance.com`)
    pub portfolio_margin_rest_api_endpoint: String,

    pub recv_window: u64,

    /// Kind of API key: HMAC secret (default), RSA or Ed25519 PKCS#8 private key.
    /// Decides how the `secret_key` given to the clients is interpreted.
    pub key_type: KeyType,

    /// Extra HTTP headers sent with every REST request, e.g. `X-MBX-TIME-UNIT`.
    pub headers: Vec<(String, String)>,

    /// HTTP(S) or SOCKS5 proxy URL for REST requests, e.g. `http://user:pass@host:8080`.
    /// Without it reqwest still honors the `HTTP_PROXY`/`HTTPS_PROXY` environment variables.
    pub proxy: Option<String>,
}

pub const SPOT_MAINNET: &str = "https://api.binance.com";
pub const SPOT_TESTNET: &str = "https://testnet.binance.vision";

pub const SPOT_WS_MAINNET: &str = "wss://stream.binance.com/ws";
pub const SPOT_WS_TESTNET: &str = "wss://testnet.binance.vision/ws";

pub const SPOT_WS_API_MAINNET: &str = "wss://ws-api.binance.com:443/ws-api/v3";
pub const SPOT_WS_API_TESTNET: &str = "wss://ws-api.testnet.binance.vision/ws-api/v3";

/// Spot Demo Trading: real market prices, simulated funds. Needs demo API keys.
pub const SPOT_DEMO: &str = "https://demo-api.binance.com";
pub const SPOT_WS_DEMO: &str = "wss://demo-stream.binance.com/ws";
pub const SPOT_WS_API_DEMO: &str = "wss://demo-ws-api.binance.com/ws-api/v3";

/// USDⓈ-M Futures Demo Trading REST endpoint. Its websocket streams are the testnet ones.
pub const FUTURES_DEMO: &str = "https://demo-fapi.binance.com";
pub const FUTURES_WS_DEMO: &str = "wss://fstream.binancefuture.com/ws";

pub const FUTURES_MAINNET: &str = "https://fapi.binance.com";
pub const FUTURES_TESTNET: &str = "https://testnet.binancefuture.com";

pub const PORTFOLIO_MARGIN_MAINNET: &str = "https://papi.binance.com";
pub const PORTFOLIO_MARGIN_TESTNET: &str = "https://testnet.binancefuture.com";

pub const FUTURES_WS_MAINNET: &str = "wss://fstream.binance.com/ws";
pub const FUTURES_WS_TESTNET: &str = "wss://fstream.binancefuture.com/ws";

/// Routed USDⓈ-M futures WebSocket base URLs.
///
/// Since 2026 Binance routes futures streams through dedicated paths: `/public` for
/// high-frequency public data (book ticker, depth), `/market` for regular market data
/// (aggTrade, markPrice, klines, tickers, liquidations) and `/private` for user data
/// streams. Un-routed connections only receive `/public` streams.
pub const FUTURES_WS_PUBLIC_MAINNET: &str = "wss://fstream.binance.com/public";
pub const FUTURES_WS_MARKET_MAINNET: &str = "wss://fstream.binance.com/market";
pub const FUTURES_WS_PRIVATE_MAINNET: &str = "wss://fstream.binance.com/private";
pub const FUTURES_WS_PUBLIC_TESTNET: &str = "wss://fstream.binancefuture.com/public";
pub const FUTURES_WS_MARKET_TESTNET: &str = "wss://fstream.binancefuture.com/market";
pub const FUTURES_WS_PRIVATE_TESTNET: &str = "wss://fstream.binancefuture.com/private";

impl Default for Config {
    fn default() -> Self {
        Self {
            rest_api_endpoint: SPOT_MAINNET.into(),
            ws_endpoint: SPOT_WS_MAINNET.into(),
            ws_api_endpoint: SPOT_WS_API_MAINNET.into(),

            futures_rest_api_endpoint: FUTURES_MAINNET.into(),
            futures_ws_endpoint: FUTURES_WS_MAINNET.into(),

            portfolio_margin_rest_api_endpoint: PORTFOLIO_MARGIN_MAINNET.into(),

            recv_window: 5000,
            key_type: KeyType::Hmac,
            headers: Vec::new(),
            proxy: None,
        }
    }
}

impl Config {
    pub fn testnet() -> Self {
        Self::default()
            .set_rest_api_endpoint(SPOT_TESTNET)
            .set_ws_endpoint(SPOT_WS_TESTNET)
            .set_ws_api_endpoint(SPOT_WS_API_TESTNET)
            .set_futures_rest_api_endpoint(FUTURES_TESTNET)
            .set_futures_ws_endpoint(FUTURES_WS_TESTNET)
            .set_portfolio_margin_rest_api_endpoint(PORTFOLIO_MARGIN_TESTNET)
    }

    /// Configuration for Binance Demo Trading (`demo-api.binance.com` and
    /// `demo-fapi.binance.com`), which replaced the testnets for most users.
    pub fn demo() -> Self {
        Self::default()
            .set_rest_api_endpoint(SPOT_DEMO)
            .set_ws_endpoint(SPOT_WS_DEMO)
            .set_ws_api_endpoint(SPOT_WS_API_DEMO)
            .set_futures_rest_api_endpoint(FUTURES_DEMO)
            .set_futures_ws_endpoint(FUTURES_WS_DEMO)
    }

    pub fn set_rest_api_endpoint<T: Into<String>>(mut self, rest_api_endpoint: T) -> Self {
        self.rest_api_endpoint = rest_api_endpoint.into();
        self
    }

    pub fn set_ws_endpoint<T: Into<String>>(mut self, ws_endpoint: T) -> Self {
        self.ws_endpoint = ws_endpoint.into();
        self
    }
    pub fn set_ws_api_endpoint<T: Into<String>>(mut self, ws_api_endpoint: T) -> Self {
        self.ws_api_endpoint = ws_api_endpoint.into();
        self
    }

    pub fn set_futures_rest_api_endpoint<T: Into<String>>(
        mut self, futures_rest_api_endpoint: T,
    ) -> Self {
        self.futures_rest_api_endpoint = futures_rest_api_endpoint.into();
        self
    }

    pub fn set_futures_ws_endpoint<T: Into<String>>(mut self, futures_ws_endpoint: T) -> Self {
        self.futures_ws_endpoint = futures_ws_endpoint.into();
        self
    }

    pub fn set_recv_window(mut self, recv_window: u64) -> Self {
        self.recv_window = recv_window;
        self
    }

    pub fn set_portfolio_margin_rest_api_endpoint<T: Into<String>>(mut self, endpoint: T) -> Self {
        self.portfolio_margin_rest_api_endpoint = endpoint.into();
        self
    }

    /// Use RSA or Ed25519 API keys: the `secret_key` passed to the clients must then be the
    /// PKCS#8 PEM private key (`-----BEGIN PRIVATE KEY-----`).
    pub fn set_key_type(mut self, key_type: KeyType) -> Self {
        self.key_type = key_type;
        self
    }

    /// Route REST requests through a proxy (`http://`, `https://` or `socks5://` URL).
    pub fn set_proxy<T: Into<String>>(mut self, proxy: T) -> Self {
        self.proxy = Some(proxy.into());
        self
    }

    /// Add a header to every REST request. Setting a header twice replaces the first value.
    pub fn set_header<K: Into<String>, V: Into<String>>(mut self, name: K, value: V) -> Self {
        let name = name.into();
        self.headers.retain(|(k, _)| !k.eq_ignore_ascii_case(&name));
        self.headers.push((name, value.into()));
        self
    }
}
