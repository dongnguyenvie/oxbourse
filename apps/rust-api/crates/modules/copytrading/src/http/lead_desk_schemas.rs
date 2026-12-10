//! What the lead portfolio desk operations share (CPY-70..CPY-75): the order, position and
//! transfer bodies, the order choices on the wire (as in the futures operations) and the request
//! helpers (the `Idempotency-Key` header, decimals, symbols).

use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use super::schemas::invalid;
use crate::app::{DeskOrder, DeskPosition, LeadTransfer};
use crate::domain::lead_desk::Direction;
use crate::domain::mirror::Side;

// A side of a lead portfolio order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioOrderSide)]
pub enum SideChoice {
    Buy,
    Sell,
}

impl SideChoice {
    fn of(s: &str) -> Self {
        if s == "sell" { Self::Sell } else { Self::Buy }
    }
}

impl From<SideChoice> for Side {
    fn from(s: SideChoice) -> Self {
        match s {
            SideChoice::Buy => Side::Buy,
            SideChoice::Sell => Side::Sell,
        }
    }
}

// The type of a lead portfolio order (FUT-3, FUT-8, FUT-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioOrderType)]
pub enum TypeChoice {
    Limit,
    Market,
    StopMarket,
    StopLimit,
    TakeProfit,
    StopLoss,
}

impl TypeChoice {
    fn of(s: &str) -> Self {
        match s {
            "market" => Self::Market,
            "stop_market" => Self::StopMarket,
            "stop_limit" => Self::StopLimit,
            "take_profit" => Self::TakeProfit,
            "stop_loss" => Self::StopLoss,
            _ => Self::Limit,
        }
    }

    /// The futures wire string in snake case.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Limit => "limit",
            Self::Market => "market",
            Self::StopMarket => "stop_market",
            Self::StopLimit => "stop_limit",
            Self::TakeProfit => "take_profit",
            Self::StopLoss => "stop_loss",
        }
    }
}

// The time in force of a `LIMIT` or `STOP_LIMIT` lead portfolio order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioTimeInForce)]
pub enum TifChoice {
    Gtc,
    Ioc,
    Fok,
    PostOnly,
}

impl TifChoice {
    fn of(s: &str) -> Option<Self> {
        match s {
            "gtc" => Some(Self::Gtc),
            "ioc" => Some(Self::Ioc),
            "fok" => Some(Self::Fok),
            "post_only" => Some(Self::PostOnly),
            _ => None,
        }
    }

    /// The futures wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Gtc => "gtc",
            Self::Ioc => "ioc",
            Self::Fok => "fok",
            Self::PostOnly => "post_only",
        }
    }
}

// The price a conditional lead portfolio order watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioWorkingType)]
pub enum WorkingTypeChoice {
    /// The mark price (RSK-1)
    Mark,
    /// The last trade price
    Last,
}

impl WorkingTypeChoice {
    fn of(s: &str) -> Option<Self> {
        match s {
            "mark" => Some(Self::Mark),
            "last" => Some(Self::Last),
            _ => None,
        }
    }

    /// The futures wire string.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Mark => "mark",
            Self::Last => "last",
        }
    }
}

// The state of a lead portfolio order (SPT-12, FUT-18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioOrderStatus)]
pub enum StatusChoice {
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

impl StatusChoice {
    fn of(s: &str) -> Self {
        match s {
            "untriggered" => Self::Untriggered,
            "new" => Self::New,
            "partially_filled" => Self::PartiallyFilled,
            "filled" => Self::Filled,
            "canceled" => Self::Canceled,
            "expired" => Self::Expired,
            "rejected" => Self::Rejected,
            _ => Self::Pending,
        }
    }
}

// The direction of a lead portfolio position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = LeadPortfolioPositionDirection)]
pub enum PositionDirection {
    Long,
    Short,
    Flat,
}

// A transfer into the lead portfolio's futures account or out of it (CPY-70).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LeadPortfolioTransferDirection)]
pub enum DirectionChoice {
    /// From my futures wallet into the portfolio
    In,
    /// From the portfolio back to my futures wallet
    Out,
}

impl From<DirectionChoice> for Direction {
    fn from(d: DirectionChoice) -> Self {
        match d {
            DirectionChoice::In => Direction::In,
            DirectionChoice::Out => Direction::Out,
        }
    }
}

impl From<Direction> for DirectionChoice {
    fn from(d: Direction) -> Self {
        match d {
            Direction::In => DirectionChoice::In,
            Direction::Out => DirectionChoice::Out,
        }
    }
}

// An order of the lead portfolio's futures account and its state (SPT-12).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioOrder)]
pub struct OrderBody {
    /// The engine order id, as digits
    order_id: String,
    symbol: String,
    #[schema(required = true)]
    client_order_id: Option<String>,
    side: SideChoice,
    #[serde(rename = "type")]
    order_type: TypeChoice,
    /// Null for a market order
    #[schema(required = true)]
    time_in_force: Option<TifChoice>,
    #[schema(required = true)]
    price: Option<String>,
    quantity: String,
    reduce_only: bool,
    /// The leverage its margin was held at
    leverage: u32,
    executed_quantity: String,
    cumulative_quote_quantity: String,
    status: StatusChoice,
    #[schema(required = true)]
    reject_reason: Option<String>,
    #[schema(required = true)]
    stop_price: Option<String>,
    /// A conditional order only
    #[schema(required = true)]
    working_type: Option<WorkingTypeChoice>,
    close_position: bool,
    /// The order a take-profit or stop-loss is attached to, as digits (FUT-8)
    #[schema(required = true)]
    parent_order_id: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<DeskOrder> for OrderBody {
    fn from(o: DeskOrder) -> Self {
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
            status: StatusChoice::of(&o.status),
            reject_reason: o.reject_reason,
            stop_price: o.stop_price,
            working_type: o.working_type.as_deref().and_then(WorkingTypeChoice::of),
            close_position: o.close_position,
            parent_order_id: o.parent_order_id.map(|id| id.to_string()),
            created_at: o.created_at,
            updated_at: o.updated_at,
        }
    }
}

// A position of the lead portfolio's futures account at the mark (FUT-14).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioPosition)]
pub struct PositionBody {
    symbol: String,
    direction: PositionDirection,
    quantity: String,
    #[schema(required = true)]
    entry_price: Option<String>,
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
    #[schema(required = true)]
    margin_ratio: Option<String>,
    #[schema(required = true)]
    liquidation_price: Option<String>,
    realized_pnl: String,
    updated_at: DateTime<Utc>,
}

impl From<DeskPosition> for PositionBody {
    fn from(p: DeskPosition) -> Self {
        Self {
            symbol: p.symbol,
            direction: match p.direction.as_str() {
                "long" => PositionDirection::Long,
                "short" => PositionDirection::Short,
                _ => PositionDirection::Flat,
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
        }
    }
}

// A transfer of the lead into or out of the portfolio's futures account (CPY-70).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LeadPortfolioTransfer)]
pub struct TransferBody {
    id: Uuid,
    direction: DirectionChoice,
    asset_id: Uuid,
    /// Minor units of USDT, an integer in a string
    amount: String,
    created_at: DateTime<Utc>,
}

impl From<LeadTransfer> for TransferBody {
    fn from(t: LeadTransfer) -> Self {
        Self {
            id: t.id,
            direction: t.direction.into(),
            asset_id: t.asset_id,
            amount: t.amount.to_string(),
            created_at: t.created_at,
        }
    }
}

// A single order answer (ENG-60, CPY-77): `{ order }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadPortfolioOrderResponse {
    pub order: OrderBody,
}

impl From<DeskOrder> for LeadPortfolioOrderResponse {
    fn from(v: DeskOrder) -> Self {
        Self { order: v.into() }
    }
}

// A single position answer (ENG-60, CPY-77): `{ position }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadPortfolioPositionResponse {
    pub position: PositionBody,
}

impl From<DeskPosition> for LeadPortfolioPositionResponse {
    fn from(v: DeskPosition) -> Self {
        Self { position: v.into() }
    }
}

// A single transfer answer (ENG-60, CPY-77): `{ transfer }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct LeadPortfolioTransferResponse {
    pub transfer: TransferBody,
}

impl From<LeadTransfer> for LeadPortfolioTransferResponse {
    fn from(v: LeadTransfer) -> Self {
        Self { transfer: v.into() }
    }
}

/// 200 when the engine answered, else 202 with the order to poll (XAP-5).
pub fn answered_status(answered: bool) -> StatusCode {
    if answered {
        StatusCode::OK
    } else {
        StatusCode::ACCEPTED
    }
}

/// The `Idempotency-Key` header: required, 1 to 128 printable ASCII characters (XAP-2).
pub fn idempotency_key(headers: &HeaderMap) -> Result<String, AppError> {
    let location = "header.Idempotency-Key";
    let value = headers
        .get("idempotency-key")
        .ok_or_else(|| invalid(location, "required"))?
        .to_str()
        .map_err(|_| invalid(location, "expected printable ASCII"))?;
    if !(1..=128).contains(&value.len()) || !value.bytes().all(|b| b.is_ascii_graphic()) {
        return Err(invalid(
            location,
            "expected 1 to 128 printable ASCII characters",
        ));
    }
    Ok(value.to_owned())
}

/// A decimal above zero.
pub fn positive(location: &str, raw: &str) -> Result<Decimal, AppError> {
    raw.parse::<Decimal>()
        .ok()
        .filter(|d| *d > Decimal::ZERO)
        .ok_or_else(|| invalid(location, "expected a decimal above 0"))
}

/// A perp symbol: 1 to 20 upper-case letters and digits.
pub fn symbol(location: &str, raw: String) -> Result<String, AppError> {
    let ok = (1..=20).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    if ok {
        Ok(raw)
    } else {
        Err(invalid(location, "expected 1 to 20 of A-Z 0-9"))
    }
}
