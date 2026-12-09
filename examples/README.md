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
