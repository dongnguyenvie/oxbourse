//! What the futures operations share: the enums on the wire, the market, order, trade and
//! position bodies, the caller's member id, the `Idempotency-Key` header (XAP-2) and the decimal,
//! id and symbol texts.

use std::str::FromStr;

use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{MemberAuth, PageInfoBody};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::{FuturesBracket, FuturesMarket, FuturesOrder, FuturesPosition, FuturesTrade};
use crate::domain::{
    MarginType, MarketStatus, OrderStatus, OrderType, PositionSide, Side, TimeInForce, WorkingType,
};

/// The `Idempotency-Key` header name (XAP-2).
pub const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

/// Largest page size.
pub const FIRST_MAX: i64 = 100;

/// Default page size.
pub fn default_first() -> i64 {
    20
}

// `FuturesOrderSide` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesOrderSide)]
pub enum SideChoice {
    Buy,
    Sell,
}

impl From<SideChoice> for Side {
    fn from(s: SideChoice) -> Self {
        match s {
            SideChoice::Buy => Side::Buy,
            SideChoice::Sell => Side::Sell,
        }
    }
}

impl SideChoice {
    fn of(stored: &str) -> Self {
        if stored == Side::Sell.as_str() {
            Self::Sell
        } else {
            Self::Buy
        }
    }
}

// `FuturesOrderType` on the wire (FUT-3): `STOP_MARKET`, `STOP_LIMIT`, `TAKE_PROFIT` and
// `STOP_LOSS` wait for their trigger (FUT-18).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesOrderType)]
pub enum TypeChoice {
    Limit,
    Market,
    StopMarket,
    StopLimit,
    TakeProfit,
    StopLoss,
}

impl TypeChoice {
    fn of(stored: &str) -> Self {
        OrderType::parse(stored).map_or(Self::Limit, Self::from)
    }
}

impl From<OrderType> for TypeChoice {
    fn from(t: OrderType) -> Self {
        match t {
            OrderType::Limit => Self::Limit,
            OrderType::Market => Self::Market,
            OrderType::StopMarket => Self::StopMarket,
            OrderType::StopLimit => Self::StopLimit,
            OrderType::TakeProfit => Self::TakeProfit,
            OrderType::StopLoss => Self::StopLoss,
        }
    }
}

impl From<TypeChoice> for OrderType {
    fn from(t: TypeChoice) -> Self {
        match t {
            TypeChoice::Limit => Self::Limit,
            TypeChoice::Market => Self::Market,
            TypeChoice::StopMarket => Self::StopMarket,
            TypeChoice::StopLimit => Self::StopLimit,
            TypeChoice::TakeProfit => Self::TakeProfit,
            TypeChoice::StopLoss => Self::StopLoss,
        }
    }
}

// `FuturesWorkingType` on the wire (FUT-3): the price a conditional order watches.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesWorkingType)]
pub enum WorkingTypeChoice {
    /// The mark price (RSK-1)
    Mark,
    /// The last trade price
    Last,
}

impl WorkingTypeChoice {
    fn of(stored: &str) -> Option<Self> {
        WorkingType::parse(stored).map(Self::from)
    }
}

impl From<WorkingType> for WorkingTypeChoice {
    fn from(w: WorkingType) -> Self {
        match w {
            WorkingType::Mark => Self::Mark,
            WorkingType::Last => Self::Last,
        }
    }
}

impl From<WorkingTypeChoice> for WorkingType {
    fn from(w: WorkingTypeChoice) -> Self {
        match w {
            WorkingTypeChoice::Mark => Self::Mark,
            WorkingTypeChoice::Last => Self::Last,
        }
    }
}

// `FuturesTimeInForce` on the wire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesTimeInForce)]
pub enum TifChoice {
    Gtc,
    Ioc,
    Fok,
    PostOnly,
}

impl TifChoice {
    fn of(stored: &str) -> Option<Self> {
        match stored {
            "gtc" => Some(Self::Gtc),
            "ioc" => Some(Self::Ioc),
            "fok" => Some(Self::Fok),
            "post_only" => Some(Self::PostOnly),
            _ => None,
        }
    }
}

impl From<TifChoice> for TimeInForce {
    fn from(t: TifChoice) -> Self {
        match t {
            TifChoice::Gtc => TimeInForce::Gtc,
            TifChoice::Ioc => TimeInForce::Ioc,
            TifChoice::Fok => TimeInForce::Fok,
            TifChoice::PostOnly => TimeInForce::PostOnly,
        }
    }
}

// `FuturesOrderStatus` on the wire (SPT-12).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesOrderStatus)]
pub enum StatusBody {
    /// A conditional order waiting for its trigger (FUT-18)
    Untriggered,
    Pending,
    New,
    PartiallyFilled,
    Filled,
    Canceled,
    Expired,
    Rejected,
}

impl From<OrderStatus> for StatusBody {
    fn from(s: OrderStatus) -> Self {
        match s {
            OrderStatus::Untriggered => Self::Untriggered,
            OrderStatus::Pending => Self::Pending,
            OrderStatus::New => Self::New,
            OrderStatus::PartiallyFilled => Self::PartiallyFilled,
            OrderStatus::Filled => Self::Filled,
            OrderStatus::Canceled => Self::Canceled,
            OrderStatus::Expired => Self::Expired,
            OrderStatus::Rejected => Self::Rejected,
        }
    }
}

// `FuturesMarketStatus` on the wire (RSK-22).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesMarketStatus)]
pub enum MarketStatusBody {
    Trading,
    ReduceOnly,
    Halted,
}

impl From<MarketStatus> for MarketStatusBody {
    fn from(s: MarketStatus) -> Self {
        match s {
            MarketStatus::Trading => Self::Trading,
            MarketStatus::ReduceOnly => Self::ReduceOnly,
            MarketStatus::Halted => Self::Halted,
        }
    }
}

// `FuturesPositionSide` on the wire (RSK-53): `BOTH` in one-way mode, `LONG` or `SHORT` in
// hedge mode.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesPositionSide)]
pub enum PositionSideChoice {
    Both,
    Long,
    Short,
}

impl From<PositionSideChoice> for PositionSide {
    fn from(s: PositionSideChoice) -> Self {
        match s {
            PositionSideChoice::Both => PositionSide::Both,
            PositionSideChoice::Long => PositionSide::Long,
            PositionSideChoice::Short => PositionSide::Short,
        }
    }
}

impl From<PositionSide> for PositionSideChoice {
    fn from(s: PositionSide) -> Self {
        match s {
            PositionSide::Both => Self::Both,
            PositionSide::Long => Self::Long,
            PositionSide::Short => Self::Short,
        }
    }
}

// `FuturesPositionDirection` on the wire.
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesPositionDirection)]
pub enum DirectionBody {
    Long,
    Short,
    Flat,
}

// A perp market (FUT-1, FUT-11). Decimals are strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesMarket)]
pub struct FuturesMarketBody {
    symbol: String,
    /// The contract's base asset code (one contract = one base unit)
    base_code: String,
    #[schema(format = Uuid)]
    settle_asset_id: String,
    tick_size: String,
    step_size: String,
    min_notional: String,
    maker_fee_bps: u32,
    taker_fee_bps: u32,
    /// Max leverage of the first bracket (RSK-6)
    max_leverage: u32,
    /// Maintenance margin rate of the first bracket, bps (RSK-3)
    mmr_bps: u32,
    /// The risk-limit tiers, ascending by notional (RSK-50)
    brackets: Vec<FuturesBracketBody>,
    #[schema(inline)]
    status: MarketStatusBody,
    #[schema(required = true)]
    last_price: Option<String>,
    #[schema(required = true)]
    mark_price: Option<String>,
}

impl From<FuturesMarket> for FuturesMarketBody {
    fn from(m: FuturesMarket) -> Self {
        Self {
            symbol: m.symbol,
            base_code: m.base_code,
            settle_asset_id: m.settle_asset_id.to_string(),
            tick_size: m.tick_size,
            step_size: m.step_size,
            min_notional: m.min_notional,
            maker_fee_bps: m.maker_fee_bps,
            taker_fee_bps: m.taker_fee_bps,
            max_leverage: m.max_leverage,
            mmr_bps: m.mmr_bps,
            brackets: m.brackets.into_iter().map(Into::into).collect(),
            status: m.status.into(),
            last_price: m.last_price,
            mark_price: m.mark_price,
        }
    }
}

// One risk-limit tier of a perp market (RSK-6, RSK-50). Amounts are settle-asset decimal strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesBracket)]
pub struct FuturesBracketBody {
    /// 1 for the lowest notional
    bracket: u32,
    /// The cap of the bracket below (exclusive); 0 for the first
    notional_floor: String,
    /// Highest notional of the bracket (inclusive); null for the last, unbounded one
    #[schema(required = true)]
    notional_cap: Option<String>,
    /// Highest leverage of a position whose notional at mark falls in the bracket
    max_leverage: u32,
    /// Maintenance margin rate, bps
    mmr_bps: u32,
    /// Deducted from notional × MMR so the maintenance margin is continuous at the floor
    maintenance_amount: String,
}

impl From<FuturesBracket> for FuturesBracketBody {
    fn from(b: FuturesBracket) -> Self {
        Self {
            bracket: b.bracket,
            notional_floor: b.notional_floor,
            notional_cap: b.notional_cap,
            max_leverage: b.max_leverage,
            mmr_bps: b.mmr_bps,
            maintenance_amount: b.maintenance_amount,
        }
    }
}

// A member's perp order and its state (SPT-12). Decimals are strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesOrder)]
pub struct FuturesOrderBody {
    /// The engine order id, as digits
    order_id: String,
    symbol: String,
    #[schema(required = true)]
    client_order_id: Option<String>,
    #[schema(inline)]
    side: SideChoice,
    #[serde(rename = "type")]
    #[schema(inline)]
    order_type: TypeChoice,
    /// Null for a market order
    #[schema(inline, required = true)]
    time_in_force: Option<TifChoice>,
    #[schema(required = true)]
    price: Option<String>,
    /// The admitted quantity (a reduce-only order is resized down to the position, FUT-9)
    quantity: String,
    reduce_only: bool,
    /// The leverage its margin was held at
    leverage: u32,
    executed_quantity: String,
    cumulative_quote_quantity: String,
    #[schema(inline)]
    status: StatusBody,
    /// The engine's reject reason, or why an untriggered order expired (`reduce_only`, `oco`,
    /// `parent_ended`, `position_closed`, `liquidation`, `market_reduce_only`,
    /// `insufficient_margin`)
    #[schema(required = true)]
    reject_reason: Option<String>,
    /// The trigger price of a conditional order
    #[schema(required = true)]
    stop_price: Option<String>,
    /// The price a conditional order watches
    #[schema(inline, required = true)]
    working_type: Option<WorkingTypeChoice>,
    /// Closes the whole position at trigger (FUT-8)
    close_position: bool,
    /// The order a take-profit or stop-loss is attached to, as digits (FUT-8)
    #[schema(required = true)]
    parent_order_id: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    /// The position the order trades (RSK-53)
    #[schema(inline)]
    position_side: PositionSideChoice,
}

impl From<FuturesOrder> for FuturesOrderBody {
    fn from(o: FuturesOrder) -> Self {
        Self {
            order_id: o.id.to_string(),
            symbol: o.symbol,
            client_order_id: o.client_order_id,
            side: SideChoice::of(&o.side),
            order_type: TypeChoice::of(&o.order_type),
            time_in_force: o.time_in_force.as_deref().and_then(TifChoice::of),
            price: o.price,
            quantity: o.quantity,
            reduce_only: o.reduce_only,
            leverage: o.leverage,
            executed_quantity: o.executed_quantity,
            cumulative_quote_quantity: o.cumulative_quote_quantity,
            status: o.status.into(),
            reject_reason: o.reject_reason,
            stop_price: o.stop_price,
            working_type: o.working_type.as_deref().and_then(WorkingTypeChoice::of),
            close_position: o.close_position,
            parent_order_id: o.parent_order_id.map(|id| id.to_string()),
            created_at: o.created_at,
            updated_at: o.updated_at,
            position_side: o.position_side.into(),
        }
    }
}

// A single order answer (ENG-60, FUT-23): `{ order }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FuturesOrderResponse {
    pub order: FuturesOrderBody,
}

impl From<FuturesOrder> for FuturesOrderResponse {
    fn from(o: FuturesOrder) -> Self {
        Self { order: o.into() }
    }
}

// One perp fill of the member, from its side (FUT-13).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesTrade)]
pub struct FuturesTradeBody {
    /// The trade id, as digits
    id: String,
    symbol: String,
    /// The member's order, as digits (`0` for an ADL reduction, RSK-52)
    order_id: String,
    #[schema(inline)]
    side: SideChoice,
    is_maker: bool,
    price: String,
    quantity: String,
    quote_quantity: String,
    /// The member's fee, settle asset
    fee: String,
    /// The realized PnL of the fill, settle asset
    realized_pnl: String,
    created_at: DateTime<Utc>,
    /// The position the fill settled on (RSK-53)
    #[schema(inline)]
    position_side: PositionSideChoice,
}

impl From<FuturesTrade> for FuturesTradeBody {
    fn from(t: FuturesTrade) -> Self {
        Self {
            id: t.id.to_string(),
            symbol: t.symbol,
            order_id: t.order_id.to_string(),
            side: SideChoice::of(&t.side),
            is_maker: t.is_maker,
            price: t.price,
            quantity: t.quantity,
            quote_quantity: t.quote_quantity,
            fee: t.fee,
            realized_pnl: t.realized_pnl,
            created_at: t.created_at,
            position_side: t.position_side.into(),
        }
    }
}

// A member's isolated position at the mark (FUT-14). Amounts in the settle asset.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesPosition)]
pub struct FuturesPositionBody {
    symbol: String,
    #[schema(inline)]
    direction: DirectionBody,
    quantity: String,
    #[schema(required = true)]
    entry_price: Option<String>,
    /// The newest mark, else the last price; null before both
    #[schema(required = true)]
    mark_price: Option<String>,
    #[schema(required = true)]
    notional: Option<String>,
    #[schema(required = true)]
    unrealized_pnl: Option<String>,
    /// The isolated margin
    margin: String,
    leverage: u32,
    #[schema(required = true)]
    maintenance_margin: Option<String>,
    /// Maintenance margin / (margin + unrealized PnL); 1 or more is liquidatable (RSK-3)
    #[schema(required = true)]
    margin_ratio: Option<String>,
    /// RSK-13; null when flat or when no price can liquidate it
    #[schema(required = true)]
    liquidation_price: Option<String>,
    realized_pnl: String,
    updated_at: DateTime<Utc>,
    /// `BOTH` in one-way mode, `LONG` or `SHORT` in hedge mode (RSK-53)
    #[schema(inline)]
    position_side: PositionSideChoice,
    /// The member's margin type on the market (RSK-51); a cross position has no liquidation price
    /// of its own
    margin_type: MarginTypeBody,
    /// The position's ADL queue quintile at the mark (RSK-52): 5 is the first fifth of the queue
    /// of its direction, 1 the last; 0 outside the queue (not in profit, flat or no mark)
    #[schema(minimum = 0, maximum = 5)]
    adl_quintile: u8,
}

// A member's margin type on a perp market (RSK-51).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = FuturesMarginType)]
pub enum MarginTypeBody {
    Isolated,
    Cross,
}

impl MarginTypeBody {
    /// The domain type.
    pub fn domain(self) -> MarginType {
        match self {
            Self::Isolated => MarginType::Isolated,
            Self::Cross => MarginType::Cross,
        }
    }
}

impl From<FuturesPosition> for FuturesPositionBody {
    fn from(p: FuturesPosition) -> Self {
        Self {
            symbol: p.symbol,
            direction: match p.direction {
                "long" => DirectionBody::Long,
                "short" => DirectionBody::Short,
                _ => DirectionBody::Flat,
            },
            quantity: p.quantity,
            entry_price: p.entry_price,
            mark_price: p.mark_price,
            notional: p.notional,
            unrealized_pnl: p.unrealized_pnl,
            margin: p.margin,
            leverage: p.leverage,
            maintenance_margin: p.maintenance_margin,
            margin_ratio: p.margin_ratio,
            liquidation_price: p.liquidation_price,
            realized_pnl: p.realized_pnl,
            updated_at: p.updated_at,
            margin_type: if p.margin_type == MarginType::Cross.as_api() {
                MarginTypeBody::Cross
            } else {
                MarginTypeBody::Isolated
            },
            position_side: p.position_side.into(),
            adl_quintile: p.adl_quintile,
        }
    }
}

// A single position answer (ENG-60, FUT-23): `{ position }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FuturesPositionResponse {
    pub position: FuturesPositionBody,
}

impl From<FuturesPosition> for FuturesPositionResponse {
    fn from(p: FuturesPosition) -> Self {
        Self { position: p.into() }
    }
}

// A page of orders (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageFuturesOrder)]
pub struct PageFuturesOrderBody {
    #[schema(nullable = true)]
    pub data: Vec<FuturesOrderBody>,
    pub page_info: PageInfoBody,
}

// A page of fills (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageFuturesTrade)]
pub struct PageFuturesTradeBody {
    #[schema(nullable = true)]
    pub data: Vec<FuturesTradeBody>,
    pub page_info: PageInfoBody,
}

/// 200 when the engine answered, 202 with the order to poll when it did not in time (XAP-5).
pub fn answered_status(answered: bool) -> StatusCode {
    if answered {
        StatusCode::OK
    } else {
        StatusCode::ACCEPTED
    }
}

/// A 422 on one field.
pub fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

/// The caller's member id.
pub fn member_id(auth: &MemberAuth) -> Result<Uuid, AppError> {
    auth.0
        .user_id
        .parse()
        .map_err(|_| AppError::internal("member id is not a uuid"))
}

/// An order id path value: digits of a positive `i64`.
pub fn order_id(location: &str, value: &str) -> Result<i64, AppError> {
    value
        .parse::<i64>()
        .ok()
        .filter(|id| *id > 0 && value.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| invalid(location, "expected an order id of digits"))
}

/// A positive decimal text (`"0.5"`), or a 422 at `location`.
pub fn positive(location: &str, text: &str) -> Result<Decimal, AppError> {
    let ok = !text.is_empty()
        && text.len() <= 40
        && text.bytes().all(|b| b.is_ascii_digit() || b == b'.');
    ok.then(|| Decimal::from_str(text).ok())
        .flatten()
        .filter(|d| *d > Decimal::ZERO)
        .ok_or_else(|| invalid(location, "expected a positive decimal string"))
}

/// A symbol filter: empty is no filter; otherwise `A-Z0-9`, 1 to 20 characters.
pub fn symbol(location: &str, value: Option<String>) -> Result<Option<String>, AppError> {
    let Some(v) = value.filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    let ok = v.len() <= 20
        && v.bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if !ok {
        return Err(invalid(location, "expected 1 to 20 of A-Z and 0-9"));
    }
    Ok(Some(v))
}

/// A required symbol.
pub fn required_symbol(location: &str, value: String) -> Result<String, AppError> {
    symbol(location, Some(value))?.ok_or_else(|| invalid(location, "required"))
}

/// The page size within 1..=100.
pub fn first(value: i64) -> Result<i64, AppError> {
    if !(1..=FIRST_MAX).contains(&value) {
        return Err(invalid("query.first", "expected number between 1 and 100"));
    }
    Ok(value)
}

/// The `Idempotency-Key` header: present, 1..=128 printable ASCII characters (XAP-2).
pub fn idempotency_key(headers: &HeaderMap) -> Result<String, AppError> {
    let location = "header.Idempotency-Key";
    let value = headers
        .get(IDEMPOTENCY_KEY)
        .ok_or_else(|| invalid(location, "required"))?
        .to_str()
        .map_err(|_| invalid(location, "expected printable ASCII"))?;
    let ok = (1..=128).contains(&value.len()) && value.bytes().all(|b| b.is_ascii_graphic());
    if !ok {
        return Err(invalid(
            location,
            "expected 1 to 128 printable ASCII characters",
        ));
    }
    Ok(value.to_owned())
}

/// The `Meta` of a staff request, for the audit log.
pub fn meta(ctx: oxb_kernel_http::RequestContext) -> crate::app::Meta {
    crate::app::Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    }
}

// One ledger entry that moved the insurance fund or liquidated a position (XAD-32, RSK-25).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminFuturesFundFlow)]
pub struct AdminFuturesFundFlowBody {
    #[schema(format = Uuid)]
    entry_id: String,
    created_at: DateTime<Utc>,
    /// `liquidation`, `funding`, `insurance` or `adjustment`
    kind: String,
    /// The entry's reference: the engine event it came from
    #[schema(required = true)]
    reference: Option<String>,
    /// Change of the fund balance in minor units, signed
    fund_delta: String,
    /// What the entry moved (the sum of its debits), minor units
    volume: String,
}

impl From<crate::app::FundFlow> for AdminFuturesFundFlowBody {
    fn from(f: crate::app::FundFlow) -> Self {
        Self {
            entry_id: f.entry_id.to_string(),
            created_at: f.created_at,
            kind: f.kind,
            reference: f.reference,
            fund_delta: f.fund_delta.to_string(),
            volume: f.volume.to_string(),
        }
    }
}

// A page of fund entries (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageAdminFuturesFundFlow)]
pub struct PageAdminFuturesFundFlowBody {
    #[schema(nullable = true)]
    pub data: Vec<AdminFuturesFundFlowBody>,
    pub page_info: PageInfoBody,
}

impl From<oxb_kernel_core::paging::Page<crate::app::FundFlow>> for PageAdminFuturesFundFlowBody {
    fn from(p: oxb_kernel_core::paging::Page<crate::app::FundFlow>) -> Self {
        Self {
            data: p.data.into_iter().map(Into::into).collect(),
            page_info: p.page_info.into(),
        }
    }
}
