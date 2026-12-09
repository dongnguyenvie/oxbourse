//! What the spot operations share: the enums on the wire, the order and trade bodies, the
//! caller's member id, the `Idempotency-Key` header (XAP-2) and the decimal and id texts.

use std::str::FromStr;

use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{MemberAuth, PageInfoBody};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::{SpotOrder, SpotTrade};
use crate::domain::{MarketStatus, OrderStatus, Side, TimeInForce};

/// The `Idempotency-Key` header name (XAP-2).
pub const IDEMPOTENCY_KEY: &str = "Idempotency-Key";

/// Largest page size.
pub const FIRST_MAX: i64 = 100;

/// Default page size.
pub fn default_first() -> i64 {
    20
}

// `SpotOrderSide` on the wire (SPT-2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = SpotOrderSide)]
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

// `SpotOrderType` on the wire (SPT-2).
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = SpotOrderType)]
pub enum TypeChoice {
    Limit,
    Market,
}

// `SpotTimeInForce` on the wire (SPT-2); POST_ONLY is the compat LIMIT_MAKER.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = SpotTimeInForce)]
pub enum TifChoice {
    Gtc,
    Ioc,
    Fok,
    PostOnly,
}

impl SideChoice {
    /// The stored value read back.
    fn of(stored: &str) -> Self {
        if stored == Side::Sell.as_str() {
            Self::Sell
        } else {
            Self::Buy
        }
    }
}

impl TypeChoice {
    /// The stored value read back.
    fn of(stored: &str) -> Self {
        if stored == "market" {
            Self::Market
        } else {
            Self::Limit
        }
    }
}

impl TifChoice {
    /// The stored value read back.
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

// `SpotMarketStatus` on the wire (SPT-9).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = SpotMarketStatus)]
pub enum MarketStatusBody {
    Trading,
    Halted,
}

impl From<MarketStatus> for MarketStatusBody {
    fn from(s: MarketStatus) -> Self {
        match s {
            MarketStatus::Trading => Self::Trading,
            MarketStatus::Halted => Self::Halted,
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

// `SpotOrderStatus` on the wire (SPT-12).
#[derive(Debug, Clone, Copy, Serialize, ToSchema)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[schema(as = SpotOrderStatus)]
pub enum StatusBody {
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

// A member order and its state (SPT-12). Decimals are strings.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotOrder)]
pub struct SpotOrderBody {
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
    #[schema(required = true)]
    quantity: Option<String>,
    #[schema(required = true)]
    quote_quantity: Option<String>,
    executed_quantity: String,
    cumulative_quote_quantity: String,
    #[schema(inline)]
    status: StatusBody,
    /// Why the engine refused the order (SPT-12)
    #[schema(required = true)]
    reject_reason: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl From<SpotOrder> for SpotOrderBody {
    fn from(o: SpotOrder) -> Self {
        Self {
            order_id: o.id.to_string(),
            symbol: o.symbol,
            client_order_id: o.client_order_id,
            side: SideChoice::of(&o.side),
            order_type: TypeChoice::of(&o.order_type),
            time_in_force: o.time_in_force.as_deref().and_then(TifChoice::of),
            price: o.price,
            quantity: o.quantity,
            quote_quantity: o.quote_quantity,
            executed_quantity: o.executed_quantity,
            cumulative_quote_quantity: o.cumulative_quote_quantity,
            status: o.status.into(),
            reject_reason: o.reject_reason,
            created_at: o.created_at,
            updated_at: o.updated_at,
        }
    }
}

// One fill of the member, from its side (SPT-8).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotTrade)]
pub struct SpotTradeBody {
    /// The trade id, as digits
    id: String,
    symbol: String,
    /// The member's order, as digits
    order_id: String,
    /// The member's side
    #[schema(inline)]
    side: SideChoice,
    /// True when the member's order was resting
    is_maker: bool,
    price: String,
    quantity: String,
    quote_quantity: String,
    /// The member's fee, in the asset it received (SPT-6)
    fee: String,
    #[schema(format = Uuid)]
    fee_asset_id: String,
    created_at: DateTime<Utc>,
}

impl From<SpotTrade> for SpotTradeBody {
    fn from(t: SpotTrade) -> Self {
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
            fee_asset_id: t.fee_asset_id.to_string(),
            created_at: t.created_at,
        }
    }
}

// A single order answer (ENG-60): `{ order }`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = SpotOrderOutput)]
pub struct SpotOrderOutputBody {
    pub order: SpotOrderBody,
}

impl From<SpotOrder> for SpotOrderOutputBody {
    fn from(o: SpotOrder) -> Self {
        Self { order: o.into() }
    }
}

// A page of orders (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageSpotOrder)]
pub struct PageSpotOrderBody {
    #[schema(nullable = true)]
    pub data: Vec<SpotOrderBody>,
    pub page_info: PageInfoBody,
}

// A page of fills (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageSpotTrade)]
pub struct PageSpotTradeBody {
    #[schema(nullable = true)]
    pub data: Vec<SpotTradeBody>,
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
    let d = ok
        .then(|| Decimal::from_str(text).ok())
        .flatten()
        .filter(|d| *d > Decimal::ZERO)
        .ok_or_else(|| invalid(location, "expected a positive decimal string"))?;
    Ok(d)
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
