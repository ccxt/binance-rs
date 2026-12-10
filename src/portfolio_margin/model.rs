use serde::{Deserialize, Serialize};
use crate::model::{string_or_float, string_or_float_opt, OrderListOrder};

pub use crate::futures::model::{AlgoOrder, Bracket, CodeMsg, OrderRateLimit};
pub use crate::model::UserDataStream;

/// Response of `GET /papi/v1/account`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AccountInformation {
    /// Portfolio margin account maintenance margin rate
    #[serde(rename = "uniMMR", with = "string_or_float")]
    pub uni_mmr: f64,
    #[serde(with = "string_or_float")]
    pub account_equity: f64,
    #[serde(with = "string_or_float")]
    pub actual_equity: f64,
    #[serde(with = "string_or_float")]
    pub account_initial_margin: f64,
    #[serde(with = "string_or_float")]
    pub account_maint_margin: f64,
    /// `NORMAL`, `MARGIN_CALL`, `SUPPLY_MARGIN`, `REDUCE_ONLY`, `ACTIVE_LIQUIDATION`,
    /// `FORCE_LIQUIDATION`, `BANKRUPTED`
    pub account_status: String,
    #[serde(with = "string_or_float")]
    pub virtual_max_withdraw_amount: f64,
    /// Empty until the account has traded
    #[serde(default, with = "string_or_float_opt")]
    pub total_available_balance: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub total_margin_open_loss: Option<f64>,
    pub update_time: u64,
}

/// Element of `GET /papi/v1/balance`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Balance {
    pub asset: String,
    #[serde(with = "string_or_float")]
    pub total_wallet_balance: f64,
    #[serde(with = "string_or_float")]
    pub cross_margin_asset: f64,
    #[serde(with = "string_or_float")]
    pub cross_margin_borrowed: f64,
    #[serde(with = "string_or_float")]
    pub cross_margin_free: f64,
    #[serde(with = "string_or_float")]
    pub cross_margin_interest: f64,
    #[serde(with = "string_or_float")]
    pub cross_margin_locked: f64,
    #[serde(with = "string_or_float")]
    pub um_wallet_balance: f64,
    #[serde(rename = "umUnrealizedPNL", with = "string_or_float")]
    pub um_unrealized_pnl: f64,
    #[serde(with = "string_or_float")]
    pub cm_wallet_balance: f64,
    /// Empty when the account has no COIN-M positions
    #[serde(rename = "cmUnrealizedPNL", default, with = "string_or_float_opt")]
    pub cm_unrealized_pnl: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub negative_balance: Option<f64>,
    pub update_time: u64,
}

/// Response of `GET /papi/v1/um/account` and `GET /papi/v1/cm/account`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FuturesAccount {
    pub assets: Vec<FuturesAsset>,
    pub positions: Vec<FuturesPosition>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FuturesAsset {
    pub asset: String,
    #[serde(with = "string_or_float")]
    pub cross_wallet_balance: f64,
    #[serde(with = "string_or_float")]
    pub cross_un_pnl: f64,
    #[serde(with = "string_or_float")]
    pub maint_margin: f64,
    #[serde(with = "string_or_float")]
    pub initial_margin: f64,
    #[serde(with = "string_or_float")]
    pub position_initial_margin: f64,
    #[serde(with = "string_or_float")]
    pub open_order_initial_margin: f64,
    pub update_time: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FuturesPosition {
    pub symbol: String,
    #[serde(with = "string_or_float", rename = "positionAmt")]
    pub position_amount: f64,
    #[serde(with = "string_or_float")]
    pub initial_margin: f64,
    #[serde(with = "string_or_float")]
    pub maint_margin: f64,
    #[serde(with = "string_or_float")]
    pub unrealized_profit: f64,
    #[serde(default, with = "string_or_float_opt")]
    pub position_initial_margin: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub open_order_initial_margin: Option<f64>,
    pub leverage: Option<String>,
    #[serde(default, with = "string_or_float_opt")]
    pub entry_price: Option<f64>,
    /// UM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_notional: Option<f64>,
    /// CM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_qty: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub notional: Option<f64>,
    pub position_side: String,
    pub update_time: u64,
}

/// Element of `GET /papi/v1/um/positionRisk` and `GET /papi/v1/cm/positionRisk`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PositionRisk {
    pub symbol: String,
    #[serde(with = "string_or_float", rename = "positionAmt")]
    pub position_amount: f64,
    #[serde(with = "string_or_float")]
    pub entry_price: f64,
    #[serde(with = "string_or_float")]
    pub mark_price: f64,
    #[serde(with = "string_or_float", rename = "unRealizedProfit")]
    pub unrealized_profit: f64,
    #[serde(with = "string_or_float")]
    pub liquidation_price: f64,
    pub leverage: String,
    /// UM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_notional_value: Option<f64>,
    /// UM only
    #[serde(default, with = "string_or_float_opt")]
    pub notional: Option<f64>,
    /// CM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_qty: Option<f64>,
    /// CM only
    #[serde(default, with = "string_or_float_opt")]
    pub notional_value: Option<f64>,
    pub position_side: String,
    pub update_time: u64,
}

/// Response of `POST /papi/v1/um/leverage` and `POST /papi/v1/cm/leverage`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ChangeLeverageResponse {
    pub leverage: u16,
    /// UM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_notional_value: Option<f64>,
    /// CM only
    #[serde(default, with = "string_or_float_opt")]
    pub max_qty: Option<f64>,
    pub symbol: String,
}

/// Response of `GET /papi/v1/um/positionSide/dual`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct PositionMode {
    pub dual_side_position: bool,
}

/// Element of `GET /papi/v1/um/userTrades` and `GET /papi/v1/cm/userTrades`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Trade {
    pub symbol: String,
    pub id: u64,
    pub order_id: u64,
    /// CM only
    pub pair: Option<String>,
    pub side: String,
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(with = "string_or_float")]
    pub qty: f64,
    #[serde(with = "string_or_float")]
    pub realized_pnl: f64,
    /// UM only
    #[serde(default, with = "string_or_float_opt")]
    pub quote_qty: Option<f64>,
    /// CM only
    pub margin_asset: Option<String>,
    /// CM only
    #[serde(default, with = "string_or_float_opt")]
    pub base_qty: Option<f64>,
    #[serde(with = "string_or_float")]
    pub commission: f64,
    pub commission_asset: String,
    pub time: u64,
    pub buyer: bool,
    pub maker: bool,
    pub position_side: String,
}

/// Element of `GET /papi/v1/um/income`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Income {
    pub symbol: String,
    pub income_type: String,
    #[serde(with = "string_or_float")]
    pub income: f64,
    pub asset: String,
    pub info: String,
    pub time: u64,
    pub tran_id: String,
    pub trade_id: String,
}

/// Response of `GET /papi/v1/um/commissionRate`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct CommissionRate {
    pub symbol: String,
    #[serde(with = "string_or_float")]
    pub maker_commission_rate: f64,
    #[serde(with = "string_or_float")]
    pub taker_commission_rate: f64,
}

/// Element of `GET /papi/v1/um/leverageBracket`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct LeverageBracket {
    pub symbol: String,
    #[serde(default, with = "string_or_float_opt")]
    pub notional_coef: Option<f64>,
    pub brackets: Vec<Bracket>,
}

/// Response of `GET /papi/v1/margin/maxBorrowable`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MaxBorrowable {
    #[serde(with = "string_or_float")]
    pub amount: f64,
    #[serde(with = "string_or_float")]
    pub borrow_limit: f64,
}

/// Response of `GET /papi/v1/margin/maxWithdraw`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MaxWithdraw {
    #[serde(with = "string_or_float")]
    pub amount: f64,
}

/// `{"tranId": ...}` acknowledgement of loans, repayments and transfers
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct TransactionId {
    pub tran_id: u64,
}

/// `{"msg": "..."}` acknowledgement
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Message {
    pub msg: String,
}

/// Response of `GET /papi/v1/repay-futures-switch`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct AutoRepayStatus {
    pub auto_repay: bool,
}

/// A USDⓈ-M or COIN-M order of the Portfolio Margin account, as returned by the
/// `um/order` and `cm/order` placement, query, cancel and modify endpoints.
///
/// Placement and cancellation responses omit `avg_price`, `orig_type` and `time`; CM orders
/// carry `pair` and `cum_base` instead of `cum_quote`.
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct FuturesOrder {
    pub order_id: u64,
    pub symbol: String,
    pub pair: Option<String>,
    pub status: String,
    pub client_order_id: String,
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(default, with = "string_or_float_opt")]
    pub avg_price: Option<f64>,
    #[serde(with = "string_or_float")]
    pub orig_qty: f64,
    #[serde(with = "string_or_float")]
    pub executed_qty: f64,
    #[serde(default, with = "string_or_float_opt")]
    pub cum_qty: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub cum_quote: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub cum_base: Option<f64>,
    pub time_in_force: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub orig_type: Option<String>,
    pub reduce_only: bool,
    pub side: String,
    pub position_side: String,
    /// Echo of the `modifyId` of a modification request
    pub modify_id: Option<i64>,
    pub self_trade_prevention_mode: Option<String>,
    pub good_till_date: Option<u64>,
    pub price_match: Option<String>,
    pub time: Option<u64>,
    pub update_time: u64,
}

/// Response of `DELETE /papi/v1/um/algo/order`
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AlgoCancelResponse {
    pub complete: bool,
}

/// A COIN-M conditional order (`cm/conditional/*` endpoints)
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalOrder {
    pub new_client_strategy_id: String,
    pub strategy_id: u64,
    /// `NEW`, `TRIGGERED`, `FINISHED`, `CANCELED`, `EXPIRED`
    pub strategy_status: String,
    /// `STOP`, `STOP_MARKET`, `TAKE_PROFIT`, `TAKE_PROFIT_MARKET`, `TRAILING_STOP_MARKET`
    pub strategy_type: String,
    #[serde(with = "string_or_float")]
    pub orig_qty: f64,
    #[serde(with = "string_or_float")]
    pub price: f64,
    pub reduce_only: bool,
    pub side: String,
    pub position_side: String,
    #[serde(with = "string_or_float")]
    pub stop_price: f64,
    pub symbol: String,
    pub pair: Option<String>,
    pub time_in_force: String,
    #[serde(default, with = "string_or_float_opt")]
    pub activate_price: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub price_rate: Option<f64>,
    pub book_time: u64,
    pub update_time: u64,
    pub working_type: Option<String>,
    pub price_protect: Option<bool>,
}

/// Element of `GET /papi/v1/um/forceOrders` and `GET /papi/v1/cm/forceOrders`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ForceOrder {
    pub order_id: u64,
    pub symbol: String,
    pub pair: Option<String>,
    pub status: String,
    pub client_order_id: String,
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(with = "string_or_float")]
    pub avg_price: f64,
    #[serde(with = "string_or_float")]
    pub orig_qty: f64,
    #[serde(with = "string_or_float")]
    pub executed_qty: f64,
    #[serde(default, with = "string_or_float_opt")]
    pub cum_quote: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub cum_base: Option<f64>,
    pub time_in_force: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub reduce_only: bool,
    pub side: String,
    pub position_side: String,
    pub orig_type: String,
    pub time: u64,
    pub update_time: u64,
}

/// A margin order of the Portfolio Margin account (`margin/order` endpoints and the
/// `orderReports` of a margin OCO).
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MarginOrder {
    pub symbol: String,
    pub order_id: u64,
    pub order_list_id: Option<i64>,
    pub client_order_id: String,
    pub orig_client_order_id: Option<String>,
    pub transact_time: Option<u64>,
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(with = "string_or_float")]
    pub orig_qty: f64,
    #[serde(with = "string_or_float")]
    pub executed_qty: f64,
    #[serde(with = "string_or_float")]
    pub cummulative_quote_qty: f64,
    pub status: String,
    pub time_in_force: String,
    #[serde(rename = "type")]
    pub type_name: String,
    pub side: String,
    #[serde(default, with = "string_or_float_opt")]
    pub stop_price: Option<f64>,
    #[serde(default, with = "string_or_float_opt")]
    pub iceberg_qty: Option<f64>,
    pub is_working: Option<bool>,
    pub time: Option<u64>,
    pub update_time: Option<u64>,
    pub account_id: Option<u64>,
    pub self_trade_prevention_mode: Option<String>,
    pub prevented_match_id: Option<serde_json::Value>,
    #[serde(default, with = "string_or_float_opt")]
    pub prevented_quantity: Option<f64>,
    /// Amount borrowed to fill a `MARGIN_BUY` order, placement response only
    #[serde(default, with = "string_or_float_opt")]
    pub margin_buy_borrow_amount: Option<f64>,
    pub margin_buy_borrow_asset: Option<String>,
    pub fills: Option<Vec<MarginFill>>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MarginFill {
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(with = "string_or_float")]
    pub qty: f64,
    #[serde(with = "string_or_float")]
    pub commission: f64,
    pub commission_asset: String,
}

/// A margin OCO of the Portfolio Margin account (`margin/order/oco`, `margin/orderList`)
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MarginOco {
    pub order_list_id: i64,
    pub contingency_type: String,
    pub list_status_type: String,
    pub list_order_status: String,
    pub list_client_order_id: String,
    pub transaction_time: u64,
    pub symbol: String,
    #[serde(default, with = "string_or_float_opt")]
    pub margin_buy_borrow_amount: Option<f64>,
    pub margin_buy_borrow_asset: Option<String>,
    pub orders: Vec<OrderListOrder>,
    pub order_reports: Option<Vec<MarginOrder>>,
}

/// Element of `GET /papi/v1/margin/myTrades`
#[derive(Debug, Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct MarginTrade {
    pub symbol: String,
    pub id: u64,
    pub order_id: u64,
    #[serde(with = "string_or_float")]
    pub price: f64,
    #[serde(with = "string_or_float")]
    pub qty: f64,
    #[serde(with = "string_or_float")]
    pub commission: f64,
    pub commission_asset: String,
    pub time: u64,
    pub is_buyer: bool,
    pub is_maker: bool,
    pub is_best_match: bool,
}
