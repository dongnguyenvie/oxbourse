//! `placeBinaryOrder`: `POST /v1/binary/orders` (BIN-10).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use oxb_mod_ledger_port::Book;
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;
use uuid::Uuid;

use crate::app::{PlaceBinaryOrder, PlacedBinaryOrder, UseCases};
use crate::domain::orders::Side;

/// The side of an order on the wire (BIN-10).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "UPPERCASE")]
#[schema(as = BinarySide)]
pub enum SideChoice {
    Up,
    Down,
}

/// The book of the active mode (LED-1, PAP-7).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = BinaryBook)]
pub enum BookChoice {
    Real,
    Paper,
}

/// The body of `placeBinaryOrder` (BIN-10).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceBinaryOrderBody {
    /// The symbol code, e.g. `BTC-USDT-1M`; it must be the round's symbol
    #[schema(pattern = r"^[A-Z0-9]{2,12}-[A-Z0-9]{2,12}-[0-9]+M$")]
    symbol: String,
    /// The round to bet on; it must be open
    #[schema(format = Uuid)]
    round_id: String,
    /// `UP` wins when the close price is above the open price, `DOWN` when below
    #[schema(inline)]
    side: SideChoice,
    /// Minor units of the quote asset, as digits, > 0
    #[schema(pattern = r"^[0-9]{1,38}$")]
    stake: String,
    /// 1 to 128 printable ASCII characters; a repeat returns the first result (XAP-2, LED-20)
    #[schema(min_length = 1, max_length = 128)]
    idempotency_key: String,
    /// The book of the active mode: real money (default) or paper (PAP-7)
    #[serde(default)]
    #[schema(inline, nullable = false)]
    book: Option<BookChoice>,
}

/// The order placed.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlaceBinaryOrderOutputBody {
    /// The order id
    #[schema(format = Uuid)]
    id: String,
    symbol: String,
    #[schema(format = Uuid)]
    round_id: String,
    #[schema(inline)]
    side: SideChoice,
    /// Minor units of the quote asset
    stake: String,
    /// The payout rate copied from the round, e.g. `0.8500`
    payout_rate: String,
    /// `open`, `won`, `lost`, `tie` or `void`
    status: String,
    /// `real` or `paper`
    book: String,
    created_at: DateTime<Utc>,
    /// True when the idempotency key was used before with this order: nothing new was written
    replayed: bool,
}

impl From<PlacedBinaryOrder> for PlaceBinaryOrderOutputBody {
    fn from(p: PlacedBinaryOrder) -> Self {
        let o = p.order;
        Self {
            id: o.id.to_string(),
            symbol: o.symbol_code,
            round_id: o.round_id.to_string(),
            side: match o.side {
                Side::Up => SideChoice::Up,
                Side::Down => SideChoice::Down,
            },
            stake: o.stake.to_string(),
            payout_rate: o.payout_rate,
            status: o.status,
            book: match o.book {
                Book::Real => "real",
                Book::Paper => "paper",
            }
            .to_owned(),
            created_at: o.created_at,
            replayed: p.replayed,
        }
    }
}

fn invalid(location: &str, message: &str) -> AppError {
    AppError::validation([FieldError::new(location, message)])
}

fn parse(member_id: &str, body: PlaceBinaryOrderBody) -> Result<PlaceBinaryOrder, AppError> {
    let key = &body.idempotency_key;
    if key.is_empty() || key.len() > 128 || !key.bytes().all(|b| (0x20..0x7f).contains(&b)) {
        return Err(invalid(
            "body.idempotencyKey",
            "expected 1 to 128 printable ASCII characters",
        ));
    }
    let stake = body
        .stake
        .parse::<i128>()
        .ok()
        .filter(|s| *s > 0 && body.stake.bytes().all(|b| b.is_ascii_digit()))
        .ok_or_else(|| invalid("body.stake", "expected digits, > 0"))?;
    Ok(PlaceBinaryOrder {
        member_id: Uuid::parse_str(member_id).map_err(AppError::internal)?,
        symbol: body.symbol,
        round_id: Uuid::parse_str(&body.round_id)
            .map_err(|_| invalid("body.roundId", "expected a UUID"))?,
        side: match body.side {
            SideChoice::Up => Side::Up,
            SideChoice::Down => Side::Down,
        },
        stake,
        book: match body.book.unwrap_or(BookChoice::Real) {
            BookChoice::Real => Book::Real,
            BookChoice::Paper => Book::Paper,
        },
        idempotency_key: body.idempotency_key,
    })
}

#[utoipa::path(
    post,
    path = "/binary/orders",
    operation_id = "placeBinaryOrder",
    tag = "binary",
    summary = "Place an Up/Down stake on an open round",
    security(("memberBearer" = [])),
    request_body = PlaceBinaryOrderBody,
    responses((status = 200, description = "OK", body = PlaceBinaryOrderOutputBody))
)]
pub(super) async fn place_binary_order(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Json(body): Json<PlaceBinaryOrderBody>,
) -> HttpResult<Json<PlaceBinaryOrderOutputBody>> {
    let out = cases.place_binary_order(parse(&m.user_id, body)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/binary/orders answers its contract and the problem codes"]
    fn place_binary_order_http() {}
}
