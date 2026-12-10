//! Binance Portfolio Margin API (`https://papi.binance.com/papi/v1`).
//!
//! One account that trades USDⓈ-M futures (`um_*`), COIN-M futures (`cm_*`) and cross
//! margin (`margin_*`) against a shared collateral pool. Order requests reuse the futures
//! request types ([`crate::futures::account::CustomOrderRequest`]) for UM and CM, and
//! [`account::MarginOrderRequest`] for margin.

pub mod account;
pub mod model;
