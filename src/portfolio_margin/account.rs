use std::collections::BTreeMap;
use std::fmt::Display;

use error_chain::bail;

use crate::account::{
    OrderSide, OrderType as SpotOrderType, SelfTradePreventionMode as SpotStp,
    TimeInForce as SpotTimeInForce,
};
use crate::api::{API, Papi};
use crate::client::Client;
use crate::errors::Result;
use crate::futures::account::{CustomOrderRequest, FuturesAccount, IncomeRequest, ModifyOrderRequest};
use crate::model::{Empty, Success};
use crate::util::{build_signed_request, uuid_futures, uuid_spot};

use super::model::{
    AccountInformation, AlgoCancelResponse, AlgoOrder, AutoRepayStatus, Balance,
    ChangeLeverageResponse, CodeMsg, CommissionRate, ConditionalOrder, ForceOrder,
    FuturesAccount as PmFuturesAccount, FuturesOrder, Income, LeverageBracket, MarginOco,
    MarginOrder, MarginTrade, MaxBorrowable, MaxWithdraw, Message, OrderRateLimit, PositionMode,
    PositionRisk, Trade, TransactionId, UserDataStream,
};

/// Client for the Portfolio Margin API (`papi.binance.com`).
#[derive(Clone)]
pub struct PortfolioMargin {
    pub client: Client,
    pub recv_window: u64,
}

/// What a margin order does with borrowing and repayment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SideEffectType {
    NoSideEffect,
    MarginBuy,
    AutoRepay,
    AutoBorrowRepay,
}

impl Display for SideEffectType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSideEffect => write!(f, "NO_SIDE_EFFECT"),
            Self::MarginBuy => write!(f, "MARGIN_BUY"),
            Self::AutoRepay => write!(f, "AUTO_REPAY"),
            Self::AutoBorrowRepay => write!(f, "AUTO_BORROW_REPAY"),
        }
    }
}

/// `POST /papi/v1/margin/order` request. Margin orders follow the spot order model.
#[derive(Debug, Clone)]
pub struct MarginOrderRequest {
    pub symbol: String,
    pub side: OrderSide,
    pub order_type: SpotOrderType,
    pub quantity: Option<f64>,
    pub quote_order_qty: Option<f64>,
    pub price: Option<f64>,
    pub stop_price: Option<f64>,
    pub iceberg_qty: Option<f64>,
    pub time_in_force: Option<SpotTimeInForce>,
    pub new_client_order_id: Option<String>,
    /// `ACK`, `RESULT` or `FULL`
    pub new_order_resp_type: Option<String>,
    pub side_effect_type: Option<SideEffectType>,
    pub self_trade_prevention_mode: Option<SpotStp>,
    /// Repay the borrowed amount automatically when the order is cancelled
    pub auto_repay_at_cancel: Option<bool>,
}

impl MarginOrderRequest {
    pub fn new<S: Into<String>>(symbol: S, side: OrderSide, order_type: SpotOrderType) -> Self {
        MarginOrderRequest {
            symbol: symbol.into(),
            side,
            order_type,
            quantity: None,
            quote_order_qty: None,
            price: None,
            stop_price: None,
            iceberg_qty: None,
            time_in_force: None,
            new_client_order_id: None,
            new_order_resp_type: None,
            side_effect_type: None,
            self_trade_prevention_mode: None,
            auto_repay_at_cancel: None,
        }
    }
}

/// `POST /papi/v1/margin/order/oco` request: a `LIMIT_MAKER` leg at `price` and a stop leg
/// at `stop_price` (a `STOP_LOSS_LIMIT` when `stop_limit_price` is set, `STOP_LOSS` otherwise).
#[derive(Debug, Clone)]
pub struct MarginOcoRequest {
    pub symbol: String,
    pub side: OrderSide,
    pub quantity: f64,
    pub price: f64,
    pub stop_price: f64,
    pub stop_limit_price: Option<f64>,
    pub stop_limit_time_in_force: Option<SpotTimeInForce>,
    pub list_client_order_id: Option<String>,
    pub limit_client_order_id: Option<String>,
    pub stop_client_order_id: Option<String>,
    pub limit_iceberg_qty: Option<f64>,
    pub stop_iceberg_qty: Option<f64>,
    pub new_order_resp_type: Option<String>,
    pub side_effect_type: Option<SideEffectType>,
}

/// Direction of a BNB transfer between the UM futures wallet and the margin wallet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BnbTransferSide {
    ToUm,
    FromUm,
}

impl Display for BnbTransferSide {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ToUm => write!(f, "TO_UM"),
            Self::FromUm => write!(f, "FROM_UM"),
        }
    }
}

fn insert_opt<T: ToString>(p: &mut BTreeMap<String, String>, key: &str, value: Option<T>) {
    if let Some(v) = value {
        p.insert(key.into(), v.to_string());
    }
}

fn history_params<S, O, T1, T2, L>(
    symbol: S, order_id: O, start_time: T1, end_time: T2, limit: L,
) -> BTreeMap<String, String>
where
    S: Into<Option<String>>,
    O: Into<Option<u64>>,
    T1: Into<Option<u64>>,
    T2: Into<Option<u64>>,
    L: Into<Option<u16>>,
{
    let mut p = BTreeMap::new();
    insert_opt(&mut p, "symbol", symbol.into());
    insert_opt(&mut p, "orderId", order_id.into());
    insert_opt(&mut p, "startTime", start_time.into());
    insert_opt(&mut p, "endTime", end_time.into());
    insert_opt(&mut p, "limit", limit.into());
    p
}

impl PortfolioMargin {
    fn get<T: serde::de::DeserializeOwned>(
        &self, route: Papi, p: BTreeMap<String, String>,
    ) -> Result<T> {
        let request = build_signed_request(p, self.recv_window)?;
        self.client
            .get_signed(API::PortfolioMargin(route), Some(request))
    }

    fn post<T: serde::de::DeserializeOwned>(
        &self, route: Papi, p: BTreeMap<String, String>,
    ) -> Result<T> {
        let request = build_signed_request(p, self.recv_window)?;
        self.client
            .post_signed(API::PortfolioMargin(route), request)
    }

    fn delete<T: serde::de::DeserializeOwned>(
        &self, route: Papi, p: BTreeMap<String, String>,
    ) -> Result<T> {
        let request = build_signed_request(p, self.recv_window)?;
        self.client
            .delete_signed(API::PortfolioMargin(route), Some(request))
    }

    fn symbol_params<S: Into<String>>(symbol: S) -> BTreeMap<String, String> {
        let mut p = BTreeMap::new();
        p.insert("symbol".into(), symbol.into());
        p
    }

    fn optional_symbol_params<S: Into<Option<String>>>(symbol: S) -> BTreeMap<String, String> {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "symbol", symbol.into());
        p
    }

    fn order_id_params<S, O, C>(
        symbol: S, order_id: O, orig_client_order_id: C,
    ) -> BTreeMap<String, String>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = Self::symbol_params(symbol);
        insert_opt(&mut p, "orderId", order_id.into());
        insert_opt(&mut p, "origClientOrderId", orig_client_order_id.into());
        p
    }

    // ---------------------------------------------------------------- general

    /// Test connectivity (`GET /papi/v1/ping`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/market-data#test-connectivity>
    pub fn ping(&self) -> Result<String> {
        self.client
            .get::<Empty>(API::PortfolioMargin(Papi::Ping), None)?;
        Ok("pong".into())
    }

    /// Account information (`GET /papi/v1/account`): equity, margin levels and status.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#account-information>
    pub fn account_information(&self) -> Result<AccountInformation> {
        self.get(Papi::Account, BTreeMap::new())
    }

    /// Balances of every asset (`GET /papi/v1/balance`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#account-balance>
    pub fn account_balance(&self) -> Result<Vec<Balance>> {
        self.get(Papi::Balance, BTreeMap::new())
    }

    /// Balance of one asset (`GET /papi/v1/balance?asset=`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#account-balance>
    pub fn asset_balance<S: Into<String>>(&self, asset: S) -> Result<Balance> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        self.get(Papi::Balance, p)
    }

    /// USDⓈ-M account details (`GET /papi/v1/um/account`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-um-account-detail>
    pub fn um_account(&self) -> Result<PmFuturesAccount> {
        self.get(Papi::UmAccount, BTreeMap::new())
    }

    /// COIN-M account details (`GET /papi/v1/cm/account`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-cm-account-detail>
    pub fn cm_account(&self) -> Result<PmFuturesAccount> {
        self.get(Papi::CmAccount, BTreeMap::new())
    }

    /// USDⓈ-M positions (`GET /papi/v1/um/positionRisk`), all symbols when `None`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#query-um-position-information>
    pub fn um_position_risk<S: Into<Option<String>>>(
        &self, symbol: S,
    ) -> Result<Vec<PositionRisk>> {
        self.get(Papi::UmPositionRisk, Self::optional_symbol_params(symbol))
    }

    /// COIN-M positions (`GET /papi/v1/cm/positionRisk`), by symbol or margin asset `pair`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#query-cm-position-information>
    pub fn cm_position_risk<S: Into<Option<String>>, P: Into<Option<String>>>(
        &self, symbol: S, pair: P,
    ) -> Result<Vec<PositionRisk>> {
        let mut p = Self::optional_symbol_params(symbol);
        insert_opt(&mut p, "pair", pair.into());
        self.get(Papi::CmPositionRisk, p)
    }

    /// Change USDⓈ-M initial leverage (`POST /papi/v1/um/leverage`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#change-um-initial-leverage>
    pub fn change_um_leverage<S: Into<String>>(
        &self, symbol: S, leverage: u16,
    ) -> Result<ChangeLeverageResponse> {
        let mut p = Self::symbol_params(symbol);
        p.insert("leverage".into(), leverage.to_string());
        self.post(Papi::UmLeverage, p)
    }

    /// Change COIN-M initial leverage (`POST /papi/v1/cm/leverage`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#change-cm-initial-leverage>
    pub fn change_cm_leverage<S: Into<String>>(
        &self, symbol: S, leverage: u16,
    ) -> Result<ChangeLeverageResponse> {
        let mut p = Self::symbol_params(symbol);
        p.insert("leverage".into(), leverage.to_string());
        self.post(Papi::CmLeverage, p)
    }

    /// Current USDⓈ-M position mode (`GET /papi/v1/um/positionSide/dual`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-um-current-position-mode>
    pub fn um_position_mode(&self) -> Result<PositionMode> {
        self.get(Papi::UmPositionSide, BTreeMap::new())
    }

    /// Switch USDⓈ-M between One-way (`false`) and Hedge (`true`) mode
    /// (`POST /papi/v1/um/positionSide/dual`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#change-um-position-mode>
    pub fn change_um_position_mode(&self, dual_side_position: bool) -> Result<CodeMsg> {
        let mut p = BTreeMap::new();
        p.insert("dualSidePosition".into(), dual_side_position.to_string());
        self.post(Papi::UmPositionSide, p)
    }

    /// USDⓈ-M trade history (`GET /papi/v1/um/userTrades`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#um-account-trade-list>
    pub fn um_user_trades<S, T1, T2, F, L>(
        &self, symbol: S, start_time: T1, end_time: T2, from_id: F, limit: L,
    ) -> Result<Vec<Trade>>
    where
        S: Into<String>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        F: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = Self::symbol_params(symbol);
        insert_opt(&mut p, "startTime", start_time.into());
        insert_opt(&mut p, "endTime", end_time.into());
        insert_opt(&mut p, "fromId", from_id.into());
        insert_opt(&mut p, "limit", limit.into());
        self.get(Papi::UmUserTrades, p)
    }

    /// COIN-M trade history (`GET /papi/v1/cm/userTrades`), by symbol or `pair`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cm-account-trade-list>
    pub fn cm_user_trades<S, P, T1, T2, F, L>(
        &self, symbol: S, pair: P, start_time: T1, end_time: T2, from_id: F, limit: L,
    ) -> Result<Vec<Trade>>
    where
        S: Into<Option<String>>,
        P: Into<Option<String>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        F: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = Self::optional_symbol_params(symbol);
        insert_opt(&mut p, "pair", pair.into());
        insert_opt(&mut p, "startTime", start_time.into());
        insert_opt(&mut p, "endTime", end_time.into());
        insert_opt(&mut p, "fromId", from_id.into());
        insert_opt(&mut p, "limit", limit.into());
        self.get(Papi::CmUserTrades, p)
    }

    /// USDⓈ-M income history (`GET /papi/v1/um/income`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-um-income-history>
    pub fn um_income(&self, req: IncomeRequest) -> Result<Vec<Income>> {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "symbol", req.symbol);
        insert_opt(&mut p, "incomeType", req.income_type.map(|t| t.to_string()));
        insert_opt(&mut p, "startTime", req.start_time);
        insert_opt(&mut p, "endTime", req.end_time);
        insert_opt(&mut p, "limit", req.limit);
        self.get(Papi::UmIncome, p)
    }

    /// USDⓈ-M commission rate (`GET /papi/v1/um/commissionRate`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-user-commission-rate-for-um>
    pub fn um_commission_rate<S: Into<String>>(&self, symbol: S) -> Result<CommissionRate> {
        self.get(Papi::UmCommissionRate, Self::symbol_params(symbol))
    }

    /// USDⓈ-M notional and leverage brackets (`GET /papi/v1/um/leverageBracket`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#um-notional-and-leverage-brackets>
    pub fn um_leverage_brackets<S: Into<Option<String>>>(
        &self, symbol: S,
    ) -> Result<Vec<LeverageBracket>> {
        self.get(
            Papi::UmLeverageBracket,
            Self::optional_symbol_params(symbol),
        )
    }

    /// Maximum amount of `asset` that can be borrowed (`GET /papi/v1/margin/maxBorrowable`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#margin-max-borrow>
    pub fn margin_max_borrowable<S: Into<String>>(&self, asset: S) -> Result<MaxBorrowable> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        self.get(Papi::MarginMaxBorrowable, p)
    }

    /// Maximum amount of `asset` that can be transferred out (`GET /papi/v1/margin/maxWithdraw`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#query-margin-max-withdraw>
    pub fn margin_max_withdraw<S: Into<String>>(&self, asset: S) -> Result<MaxWithdraw> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        self.get(Papi::MarginMaxWithdraw, p)
    }

    /// Borrow for margin (`POST /papi/v1/marginLoan`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#margin-account-borrow>
    pub fn margin_borrow<S: Into<String>>(&self, asset: S, amount: f64) -> Result<TransactionId> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        p.insert("amount".into(), amount.to_string());
        self.post(Papi::MarginLoan, p)
    }

    /// Repay a margin loan (`POST /papi/v1/repayLoan`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#margin-account-repay>
    pub fn margin_repay<S: Into<String>>(&self, asset: S, amount: f64) -> Result<TransactionId> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        p.insert("amount".into(), amount.to_string());
        self.post(Papi::RepayLoan, p)
    }

    /// Move BNB between the UM futures and margin wallets (`POST /papi/v1/bnb-transfer`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#bnb-transfer>
    pub fn bnb_transfer(&self, amount: f64, side: BnbTransferSide) -> Result<TransactionId> {
        let mut p = BTreeMap::new();
        p.insert("amount".into(), amount.to_string());
        p.insert("transferSide".into(), side.to_string());
        self.post(Papi::BnbTransfer, p)
    }

    /// Transfer all assets from the futures wallets to the margin wallet
    /// (`POST /papi/v1/auto-collection`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#fund-auto-collection>
    pub fn fund_auto_collection(&self) -> Result<Message> {
        self.post(Papi::AutoCollection, BTreeMap::new())
    }

    /// Transfer one asset from the futures wallets to the margin wallet
    /// (`POST /papi/v1/asset-collection`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#fund-collection-by-asset>
    pub fn fund_collection_by_asset<S: Into<String>>(&self, asset: S) -> Result<Message> {
        let mut p = BTreeMap::new();
        p.insert("asset".into(), asset.into());
        self.post(Papi::AssetCollection, p)
    }

    /// Whether futures negative balances are repaid automatically
    /// (`GET /papi/v1/repay-futures-switch`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#get-auto-repay-futures-status>
    pub fn auto_repay_futures_status(&self) -> Result<AutoRepayStatus> {
        self.get(Papi::RepayFuturesSwitch, BTreeMap::new())
    }

    /// Toggle automatic repayment of futures negative balances
    /// (`POST /papi/v1/repay-futures-switch`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#change-auto-repay-futures-status>
    pub fn change_auto_repay_futures_status(&self, auto_repay: bool) -> Result<Message> {
        let mut p = BTreeMap::new();
        p.insert("autoRepay".into(), auto_repay.to_string());
        self.post(Papi::RepayFuturesSwitch, p)
    }

    /// Repay the futures negative balance now (`POST /papi/v1/repay-futures-negative-balance`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#repay-futures-negative-balance>
    pub fn repay_futures_negative_balance(&self) -> Result<Message> {
        self.post(Papi::RepayFuturesNegativeBalance, BTreeMap::new())
    }

    /// Order rate limits of the account (`GET /papi/v1/rateLimit/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/account#query-user-rate-limit>
    pub fn order_rate_limits(&self) -> Result<Vec<OrderRateLimit>> {
        self.get(Papi::RateLimitOrder, BTreeMap::new())
    }

    /// Start a user data stream (`POST /papi/v1/listenKey`). Connect it at
    /// `wss://fstream.binance.com/pm/ws/<listenKey>`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/user-data-streams#start-user-data-stream>
    pub fn start_user_data_stream(&self) -> Result<UserDataStream> {
        self.client.post(API::PortfolioMargin(Papi::ListenKey))
    }

    /// Keep a user data stream alive (`PUT /papi/v1/listenKey`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/user-data-streams#keepalive-user-data-stream>
    pub fn keep_alive_user_data_stream(&self, listen_key: &str) -> Result<Success> {
        self.client
            .put(API::PortfolioMargin(Papi::ListenKey), listen_key)
    }

    /// Close a user data stream (`DELETE /papi/v1/listenKey`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/user-data-streams#close-user-data-stream>
    pub fn close_user_data_stream(&self, listen_key: &str) -> Result<Success> {
        self.client
            .delete(API::PortfolioMargin(Papi::ListenKey), listen_key)
    }

    // ---------------------------------------------------------------- UM orders

    /// Place a USDⓈ-M `LIMIT` or `MARKET` order (`POST /papi/v1/um/order`). Conditional
    /// types go through [`PortfolioMargin::um_algo_order`].
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-um-order>
    pub fn um_order(&self, req: CustomOrderRequest) -> Result<FuturesOrder> {
        self.um_order_with_params(req, BTreeMap::new())
    }

    /// Same as [`PortfolioMargin::um_order`] with extra raw request parameters.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-um-order>
    pub fn um_order_with_params(
        &self, req: CustomOrderRequest, params: BTreeMap<String, String>,
    ) -> Result<FuturesOrder> {
        if req.order_type.is_conditional() {
            bail!(format!(
                "{} orders are conditional and must be placed with um_algo_order",
                req.order_type
            ));
        }
        self.post(
            Papi::UmOrder,
            FuturesAccount::build_order(req, Some(params)),
        )
    }

    /// Modify an open USDⓈ-M `LIMIT` order (`PUT /papi/v1/um/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#modify-um-order>
    pub fn modify_um_order(&self, req: ModifyOrderRequest) -> Result<FuturesOrder> {
        let mut p = BTreeMap::new();
        p.insert("symbol".into(), req.symbol);
        p.insert("side".into(), req.side.to_string());
        p.insert("quantity".into(), req.quantity.to_string());
        insert_opt(&mut p, "orderId", req.order_id);
        insert_opt(&mut p, "origClientOrderId", req.orig_client_order_id);
        insert_opt(&mut p, "price", req.price);
        insert_opt(&mut p, "priceMatch", req.price_match.map(|m| m.to_string()));
        insert_opt(&mut p, "modifyId", req.modify_id);
        let request = build_signed_request(p, self.recv_window)?;
        self.client
            .put_signed(API::PortfolioMargin(Papi::UmOrder), request)
    }

    /// Cancel a USDⓈ-M order (`DELETE /papi/v1/um/order`) by id or client order id.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-um-order>
    pub fn cancel_um_order<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<FuturesOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.delete(
            Papi::UmOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Cancel all open USDⓈ-M orders of a symbol (`DELETE /papi/v1/um/allOpenOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-all-um-open-orders>
    pub fn cancel_all_um_open_orders<S: Into<String>>(&self, symbol: S) -> Result<CodeMsg> {
        self.delete(Papi::UmAllOpenOrders, Self::symbol_params(symbol))
    }

    /// Query a USDⓈ-M order (`GET /papi/v1/um/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-um-order>
    pub fn um_order_status<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<FuturesOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.get(
            Papi::UmOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Query an open USDⓈ-M order (`GET /papi/v1/um/openOrder`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-current-um-open-order>
    pub fn um_open_order<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<FuturesOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.get(
            Papi::UmOpenOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Open USDⓈ-M orders (`GET /papi/v1/um/openOrders`), all symbols when `None`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-current-um-open-orders>
    pub fn um_open_orders<S: Into<Option<String>>>(&self, symbol: S) -> Result<Vec<FuturesOrder>> {
        self.get(Papi::UmOpenOrders, Self::optional_symbol_params(symbol))
    }

    /// All USDⓈ-M orders of a symbol (`GET /papi/v1/um/allOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-um-orders>
    pub fn um_all_orders<S, O, T1, T2, L>(
        &self, symbol: S, order_id: O, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<FuturesOrder>>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        self.get(
            Papi::UmAllOrders,
            history_params(Some(symbol.into()), order_id, start_time, end_time, limit),
        )
    }

    /// The account's USDⓈ-M liquidation orders (`GET /papi/v1/um/forceOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-users-um-force-orders>
    pub fn um_force_orders<S, A, T1, T2, L>(
        &self, symbol: S, auto_close_type: A, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<ForceOrder>>
    where
        S: Into<Option<String>>,
        A: Into<Option<String>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(symbol, None, start_time, end_time, limit);
        insert_opt(&mut p, "autoCloseType", auto_close_type.into());
        self.get(Papi::UmForceOrders, p)
    }

    /// Place a USDⓈ-M conditional order (`POST /papi/v1/um/algo/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-um-algo-order>
    pub fn um_algo_order(&self, req: CustomOrderRequest) -> Result<AlgoOrder> {
        if !req.order_type.is_conditional() {
            bail!(format!(
                "{} orders are not conditional and must be placed with um_order",
                req.order_type
            ));
        }
        self.post(
            Papi::UmAlgoOrder,
            FuturesAccount::build_algo_order(req, None),
        )
    }

    /// Cancel a USDⓈ-M conditional order (`DELETE /papi/v1/um/algo/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-um-algo-order>
    pub fn cancel_um_algo_order<A, C>(
        &self, algo_id: A, client_algo_id: C,
    ) -> Result<AlgoCancelResponse>
    where
        A: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "algoId", algo_id.into());
        insert_opt(&mut p, "clientAlgoId", client_algo_id.into());
        self.delete(Papi::UmAlgoOrder, p)
    }

    /// Cancel all open USDⓈ-M conditional orders of a symbol
    /// (`DELETE /papi/v1/um/algo/allOpenOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-all-um-algo-open-orders>
    pub fn cancel_all_um_algo_open_orders<S: Into<String>>(&self, symbol: S) -> Result<CodeMsg> {
        self.delete(Papi::UmAlgoAllOpenOrders, Self::symbol_params(symbol))
    }

    /// Query a USDⓈ-M conditional order (`GET /papi/v1/um/algo/algoOrder`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-current-um-open-algo-order>
    pub fn um_algo_order_status<A, C>(&self, algo_id: A, client_algo_id: C) -> Result<AlgoOrder>
    where
        A: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "algoId", algo_id.into());
        insert_opt(&mut p, "clientAlgoId", client_algo_id.into());
        self.get(Papi::UmAlgoAlgoOrder, p)
    }

    /// Open USDⓈ-M conditional orders (`GET /papi/v1/um/algo/openAlgoOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-current-um-open-algo-orders>
    pub fn um_open_algo_orders<S: Into<Option<String>>>(
        &self, symbol: S,
    ) -> Result<Vec<AlgoOrder>> {
        self.get(
            Papi::UmAlgoOpenAlgoOrders,
            Self::optional_symbol_params(symbol),
        )
    }

    /// USDⓈ-M conditional order history (`GET /papi/v1/um/algo/allAlgoOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-um-algo-order-history>
    pub fn um_all_algo_orders<S, A, T1, T2, L>(
        &self, symbol: S, algo_id: A, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<AlgoOrder>>
    where
        S: Into<Option<String>>,
        A: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(symbol, None, start_time, end_time, limit);
        insert_opt(&mut p, "algoId", algo_id.into());
        self.get(Papi::UmAlgoAllAlgoOrders, p)
    }

    // ---------------------------------------------------------------- CM orders

    /// Place a COIN-M `LIMIT` or `MARKET` order (`POST /papi/v1/cm/order`). Conditional
    /// types go through [`PortfolioMargin::cm_conditional_order`].
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-cm-order>
    pub fn cm_order(&self, req: CustomOrderRequest) -> Result<FuturesOrder> {
        if req.order_type.is_conditional() {
            bail!(format!(
                "{} orders are conditional and must be placed with cm_conditional_order",
                req.order_type
            ));
        }
        self.post(Papi::CmOrder, FuturesAccount::build_order(req, None))
    }

    /// Cancel a COIN-M order (`DELETE /papi/v1/cm/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-cm-order>
    pub fn cancel_cm_order<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<FuturesOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.delete(
            Papi::CmOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Cancel all open COIN-M orders of a symbol (`DELETE /papi/v1/cm/allOpenOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-all-cm-open-orders>
    pub fn cancel_all_cm_open_orders<S: Into<String>>(&self, symbol: S) -> Result<CodeMsg> {
        self.delete(Papi::CmAllOpenOrders, Self::symbol_params(symbol))
    }

    /// Query a COIN-M order (`GET /papi/v1/cm/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-cm-order>
    pub fn cm_order_status<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<FuturesOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.get(
            Papi::CmOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Open COIN-M orders (`GET /papi/v1/cm/openOrders`), by symbol or `pair`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-current-cm-open-orders>
    pub fn cm_open_orders<S: Into<Option<String>>, P: Into<Option<String>>>(
        &self, symbol: S, pair: P,
    ) -> Result<Vec<FuturesOrder>> {
        let mut p = Self::optional_symbol_params(symbol);
        insert_opt(&mut p, "pair", pair.into());
        self.get(Papi::CmOpenOrders, p)
    }

    /// All COIN-M orders (`GET /papi/v1/cm/allOrders`), by symbol or `pair`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-cm-orders>
    pub fn cm_all_orders<S, P, O, T1, T2, L>(
        &self, symbol: S, pair: P, order_id: O, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<FuturesOrder>>
    where
        S: Into<Option<String>>,
        P: Into<Option<String>>,
        O: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(symbol, order_id, start_time, end_time, limit);
        insert_opt(&mut p, "pair", pair.into());
        self.get(Papi::CmAllOrders, p)
    }

    /// The account's COIN-M liquidation orders (`GET /papi/v1/cm/forceOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-users-cm-force-orders>
    pub fn cm_force_orders<S, A, T1, T2, L>(
        &self, symbol: S, auto_close_type: A, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<ForceOrder>>
    where
        S: Into<Option<String>>,
        A: Into<Option<String>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(symbol, None, start_time, end_time, limit);
        insert_opt(&mut p, "autoCloseType", auto_close_type.into());
        self.get(Papi::CmForceOrders, p)
    }

    /// Place a COIN-M conditional order (`POST /papi/v1/cm/conditional/order`).
    ///
    /// The order type becomes `strategyType`, `stop_price` is the trigger and the client id
    /// is sent as `newClientStrategyId`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-cm-conditional-order>
    pub fn cm_conditional_order(&self, req: CustomOrderRequest) -> Result<ConditionalOrder> {
        if !req.order_type.is_conditional() {
            bail!(format!(
                "{} orders are not conditional and must be placed with cm_order",
                req.order_type
            ));
        }
        let mut p = BTreeMap::new();
        p.insert("symbol".into(), req.symbol);
        p.insert("side".into(), req.side.to_string());
        p.insert("strategyType".into(), req.order_type.to_string());
        insert_opt(
            &mut p,
            "positionSide",
            req.position_side.map(|s| s.to_string()),
        );
        insert_opt(
            &mut p,
            "timeInForce",
            req.time_in_force.map(|t| t.to_string()),
        );
        insert_opt(&mut p, "quantity", req.qty);
        insert_opt(&mut p, "reduceOnly", req.reduce_only);
        insert_opt(&mut p, "price", req.price);
        insert_opt(&mut p, "stopPrice", req.stop_price);
        insert_opt(&mut p, "activationPrice", req.activation_price);
        insert_opt(&mut p, "callbackRate", req.callback_rate);
        insert_opt(
            &mut p,
            "workingType",
            req.working_type.map(|w| w.to_string()),
        );
        insert_opt(
            &mut p,
            "priceProtect",
            req.price_protect.map(|b| b.to_string().to_uppercase()),
        );
        p.insert(
            "newClientStrategyId".into(),
            req.client_algo_id
                .or(req.new_client_order_id)
                .unwrap_or_else(uuid_futures),
        );
        self.post(Papi::CmConditionalOrder, p)
    }

    /// Cancel a COIN-M conditional order (`DELETE /papi/v1/cm/conditional/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-cm-conditional-order>
    pub fn cancel_cm_conditional_order<S, I, C>(
        &self, symbol: S, strategy_id: I, new_client_strategy_id: C,
    ) -> Result<ConditionalOrder>
    where
        S: Into<String>,
        I: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = Self::symbol_params(symbol);
        insert_opt(&mut p, "strategyId", strategy_id.into());
        insert_opt(&mut p, "newClientStrategyId", new_client_strategy_id.into());
        self.delete(Papi::CmConditionalOrder, p)
    }

    /// Cancel all open COIN-M conditional orders of a symbol
    /// (`DELETE /papi/v1/cm/conditional/allOpenOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-all-cm-open-conditional-orders>
    pub fn cancel_all_cm_open_conditional_orders<S: Into<String>>(
        &self, symbol: S,
    ) -> Result<CodeMsg> {
        self.delete(
            Papi::CmConditionalAllOpenOrders,
            Self::symbol_params(symbol),
        )
    }

    /// Open COIN-M conditional orders (`GET /papi/v1/cm/conditional/openOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-current-cm-open-conditional-orders>
    pub fn cm_open_conditional_orders<S: Into<Option<String>>>(
        &self, symbol: S,
    ) -> Result<Vec<ConditionalOrder>> {
        self.get(
            Papi::CmConditionalOpenOrders,
            Self::optional_symbol_params(symbol),
        )
    }

    /// COIN-M conditional order history (`GET /papi/v1/cm/conditional/orderHistory`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-cm-conditional-order-history>
    pub fn cm_conditional_order_history<S, I, T1, T2, L>(
        &self, symbol: S, strategy_id: I, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<ConditionalOrder>>
    where
        S: Into<Option<String>>,
        I: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(symbol, None, start_time, end_time, limit);
        insert_opt(&mut p, "strategyId", strategy_id.into());
        self.get(Papi::CmConditionalOrderHistory, p)
    }

    // ---------------------------------------------------------------- margin orders

    /// Place a margin order (`POST /papi/v1/margin/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#new-margin-order>
    pub fn margin_order(&self, req: MarginOrderRequest) -> Result<MarginOrder> {
        let mut p = BTreeMap::new();
        p.insert("symbol".into(), req.symbol);
        p.insert("side".into(), req.side.to_string());
        p.insert("type".into(), req.order_type.to_string());
        insert_opt(&mut p, "quantity", req.quantity);
        insert_opt(&mut p, "quoteOrderQty", req.quote_order_qty);
        insert_opt(&mut p, "price", req.price);
        insert_opt(&mut p, "stopPrice", req.stop_price);
        insert_opt(&mut p, "icebergQty", req.iceberg_qty);
        insert_opt(
            &mut p,
            "timeInForce",
            req.time_in_force.map(|t| t.to_string()),
        );
        p.insert(
            "newClientOrderId".into(),
            req.new_client_order_id.unwrap_or_else(uuid_spot),
        );
        // Only `MARKET` and `LIMIT` orders are answered in full by default; the `ACK` of the other
        // types lacks most `MarginOrder` fields and would be reported as a decoding error.
        let resp_type = req.new_order_resp_type.or_else(|| {
            (!matches!(req.order_type, SpotOrderType::Limit | SpotOrderType::Market))
                .then(|| "FULL".into())
        });
        insert_opt(&mut p, "newOrderRespType", resp_type);
        insert_opt(
            &mut p,
            "sideEffectType",
            req.side_effect_type.map(|s| s.to_string()),
        );
        insert_opt(
            &mut p,
            "selfTradePreventionMode",
            req.self_trade_prevention_mode.map(|s| s.to_string()),
        );
        insert_opt(&mut p, "autoRepayAtCancel", req.auto_repay_at_cancel);
        self.post(Papi::MarginOrder, p)
    }

    /// Cancel a margin order (`DELETE /papi/v1/margin/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-margin-account-order>
    pub fn cancel_margin_order<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<MarginOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.delete(
            Papi::MarginOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Cancel all open margin orders of a symbol (`DELETE /papi/v1/margin/allOpenOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-margin-account-all-open-orders-on-a-symbol>
    pub fn cancel_all_margin_open_orders<S: Into<String>>(
        &self, symbol: S,
    ) -> Result<Vec<serde_json::Value>> {
        self.delete(Papi::MarginAllOpenOrders, Self::symbol_params(symbol))
    }

    /// Query a margin order (`GET /papi/v1/margin/order`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-margin-account-order>
    pub fn margin_order_status<S, O, C>(
        &self, symbol: S, order_id: O, orig_client_order_id: C,
    ) -> Result<MarginOrder>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        self.get(
            Papi::MarginOrder,
            Self::order_id_params(symbol, order_id, orig_client_order_id),
        )
    }

    /// Open margin orders (`GET /papi/v1/margin/openOrders`), all symbols when `None`.
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-current-margin-open-order>
    pub fn margin_open_orders<S: Into<Option<String>>>(
        &self, symbol: S,
    ) -> Result<Vec<MarginOrder>> {
        self.get(Papi::MarginOpenOrders, Self::optional_symbol_params(symbol))
    }

    /// All margin orders of a symbol (`GET /papi/v1/margin/allOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-all-margin-account-orders>
    pub fn margin_all_orders<S, O, T1, T2, L>(
        &self, symbol: S, order_id: O, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<MarginOrder>>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        self.get(
            Papi::MarginAllOrders,
            history_params(Some(symbol.into()), order_id, start_time, end_time, limit),
        )
    }

    /// Place a margin OCO (`POST /papi/v1/margin/order/oco`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#margin-account-new-oco>
    pub fn margin_oco_order(&self, req: MarginOcoRequest) -> Result<MarginOco> {
        let mut p = BTreeMap::new();
        p.insert("symbol".into(), req.symbol);
        p.insert("side".into(), req.side.to_string());
        p.insert("quantity".into(), req.quantity.to_string());
        p.insert("price".into(), req.price.to_string());
        p.insert("stopPrice".into(), req.stop_price.to_string());
        insert_opt(&mut p, "stopLimitPrice", req.stop_limit_price);
        insert_opt(
            &mut p,
            "stopLimitTimeInForce",
            req.stop_limit_time_in_force.map(|t| t.to_string()),
        );
        insert_opt(&mut p, "listClientOrderId", req.list_client_order_id);
        p.insert(
            "limitClientOrderId".into(),
            req.limit_client_order_id.unwrap_or_else(uuid_spot),
        );
        p.insert(
            "stopClientOrderId".into(),
            req.stop_client_order_id.unwrap_or_else(uuid_spot),
        );
        insert_opt(&mut p, "limitIcebergQty", req.limit_iceberg_qty);
        insert_opt(&mut p, "stopIcebergQty", req.stop_iceberg_qty);
        insert_opt(&mut p, "newOrderRespType", req.new_order_resp_type);
        insert_opt(
            &mut p,
            "sideEffectType",
            req.side_effect_type.map(|s| s.to_string()),
        );
        self.post(Papi::MarginOrderOco, p)
    }

    /// Cancel a margin OCO (`DELETE /papi/v1/margin/orderList`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#cancel-margin-account-oco-orders>
    pub fn cancel_margin_oco<S, O, C>(
        &self, symbol: S, order_list_id: O, list_client_order_id: C,
    ) -> Result<MarginOco>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = Self::symbol_params(symbol);
        insert_opt(&mut p, "orderListId", order_list_id.into());
        insert_opt(&mut p, "listClientOrderId", list_client_order_id.into());
        self.delete(Papi::MarginOrderList, p)
    }

    /// Query a margin OCO (`GET /papi/v1/margin/orderList`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-margin-accounts-oco>
    pub fn margin_oco_status<O, C>(
        &self, order_list_id: O, orig_client_order_id: C,
    ) -> Result<MarginOco>
    where
        O: Into<Option<u64>>,
        C: Into<Option<String>>,
    {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "orderListId", order_list_id.into());
        insert_opt(&mut p, "origClientOrderId", orig_client_order_id.into());
        self.get(Papi::MarginOrderList, p)
    }

    /// Open margin OCOs (`GET /papi/v1/margin/openOrderList`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-margin-accounts-open-oco>
    pub fn margin_open_ocos(&self) -> Result<Vec<MarginOco>> {
        self.get(Papi::MarginOpenOrderList, BTreeMap::new())
    }

    /// All margin OCOs (`GET /papi/v1/margin/allOrderList`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-margin-accounts-all-oco>
    pub fn margin_all_ocos<F, T1, T2, L>(
        &self, from_id: F, start_time: T1, end_time: T2, limit: L,
    ) -> Result<Vec<MarginOco>>
    where
        F: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(None, None, start_time, end_time, limit);
        insert_opt(&mut p, "fromId", from_id.into());
        self.get(Papi::MarginAllOrderList, p)
    }

    /// Margin trade history (`GET /papi/v1/margin/myTrades`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#margin-account-trade-list>
    pub fn margin_my_trades<S, O, T1, T2, F, L>(
        &self, symbol: S, order_id: O, start_time: T1, end_time: T2, from_id: F, limit: L,
    ) -> Result<Vec<MarginTrade>>
    where
        S: Into<String>,
        O: Into<Option<u64>>,
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        F: Into<Option<u64>>,
        L: Into<Option<u16>>,
    {
        let mut p = history_params(Some(symbol.into()), order_id, start_time, end_time, limit);
        insert_opt(&mut p, "fromId", from_id.into());
        self.get(Papi::MarginMyTrades, p)
    }

    /// The account's margin liquidation orders (`GET /papi/v1/margin/forceOrders`).
    ///
    /// Binance API docs: <https://developers.binance.com/docs/derivatives/portfolio-margin/trade#query-users-margin-force-orders>
    pub fn margin_force_orders<T1, T2, C, S>(
        &self, start_time: T1, end_time: T2, current: C, size: S,
    ) -> Result<serde_json::Value>
    where
        T1: Into<Option<u64>>,
        T2: Into<Option<u64>>,
        C: Into<Option<u32>>,
        S: Into<Option<u32>>,
    {
        let mut p = BTreeMap::new();
        insert_opt(&mut p, "startTime", start_time.into());
        insert_opt(&mut p, "endTime", end_time.into());
        insert_opt(&mut p, "current", current.into());
        insert_opt(&mut p, "size", size.into());
        self.get(Papi::MarginForceOrders, p)
    }
}
