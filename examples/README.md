# Usage

## Binance Endpoints

cargo run --release --example "binance_endpoints"

## Binance Websockets

cargo run --release --example "binance_websockets"

## Binance Websockets - Save all trades to file

cargo run --release --example "binance_save_all_trades"

## Binance Futures Endpoints

cargo run --release --example "binance_futures_endpoints"

## Binance Futures - TradFi perpetuals (stocks, commodities, FX)

BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --release --example "binance_futures_tradfi"

## Demo Trading - end-to-end run with real orders on the demo exchange

BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --release --example "binance_demo_trading"

## Custom request headers

BINANCE_APIKEY=... BINANCE_SECRET=... cargo run --release --example "custom-headers-request"

## RSA and Ed25519 API keys

BINANCE_APIKEY=... BINANCE_RSA_KEY=path/to/private.pem cargo run --release --example "binance-rsa-keys"

BINANCE_APIKEY=... BINANCE_ED25519_KEY=path/to/private.pem cargo run --release --example "binance-Ed25519-keys"

## Proxy

BINANCE_PROXY=http://127.0.0.1:8080 cargo run --release --example "binance-proxy"
