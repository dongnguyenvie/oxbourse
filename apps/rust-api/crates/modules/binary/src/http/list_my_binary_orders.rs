//! `listMyBinaryOrders`: `GET /v1/binary/orders` (BIN-16).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::paging::Page;
use oxb_kernel_core::{AppError, FieldError, PageInput};
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};
use uuid::Uuid;

use super::place_binary_order::{BookChoice, SideChoice};
use crate::app::{MyBinaryOrdersFilter, OrderView, UseCases};

const FIRST_MAX: i64 = 100;

/// The status of an order (BIN-18).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = BinaryOrderStatus)]
pub enum OrderStatusChoice {
    Open,
    Won,
    Lost,
    Tie,
    Void,
}

impl OrderStatusChoice {
    fn as_str(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Won => "won",
            Self::Lost => "lost",
            Self::Tie => "tie",
            Self::Void => "void",
        }
    }
}

// The query of `listMyBinaryOrders`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListMyBinaryOrdersQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Real money (default) or paper trading (PAP-7)
    #[serde(default)]
    #[param(inline)]
    book: Option<BookChoice>,
    /// A symbol code such as `BTC-USDT-1M`
    #[serde(default)]
    symbol: Option<String>,
    #[serde(default)]
    #[param(inline)]
    status: Option<OrderStatusChoice>,
}

use oxb_kernel_core::paging::default_first;

/// An order of the member with its result and the prices of its round (BIN-12); with `seq` added,
/// the data of the realtime event `binary.order` (XAP-21).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = BinaryOrder)]
pub struct BinaryOrderBody {
    #[schema(format = Uuid)]
    id: String,
    /// The symbol code, e.g. `BTC-USDT-1M`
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
    /// What settlement paid back, minor units (stake + winnings, the stake on a tie or void, 0 on
    /// a loss); null while open
    #[schema(required = true)]
    payout: Option<String>,
    /// `real` or `paper`
    book: String,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    settled_at: Option<DateTime<Utc>>,
    /// The status of the round
    round_status: String,
    locks_at: DateTime<Utc>,
    settles_at: DateTime<Utc>,
    /// Decimal string, set at lock
    #[schema(required = true)]
    open_price: Option<String>,
    /// Decimal string, set at settle
    #[schema(required = true)]
    close_price: Option<String>,
}

impl From<OrderView> for BinaryOrderBody {
    fn from(o: OrderView) -> Self {
        Self {
            id: o.id.to_string(),
            symbol: o.symbol_code,
            round_id: o.round_id.to_string(),
            side: if o.side == "down" {
                SideChoice::Down
            } else {
                SideChoice::Up
            },
            stake: o.stake,
            payout_rate: o.payout_rate,
            status: o.status,
            payout: o.payout,
            book: o.book,
            created_at: o.created_at,
            settled_at: o.settled_at,
            round_status: o.round_status,
            locks_at: o.locks_at,
            settles_at: o.settles_at,
            open_price: o.open_price,
            close_price: o.close_price,
        }
    }
}

// The response of `listMyBinaryOrders`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageBinaryOrder)]
pub struct PageBinaryOrderBody {
    #[schema(nullable = true)]
    data: Vec<BinaryOrderBody>,
    page_info: PageInfoBody,
}

impl From<Page<OrderView>> for PageBinaryOrderBody {
    fn from(page: Page<OrderView>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/binary/orders",
    operation_id = "listMyBinaryOrders",
    tag = "binary",
    summary = "The member's binary orders of one book, newest first",
    security(("memberBearer" = [])),
    params(ListMyBinaryOrdersQuery),
    responses((status = 200, description = "OK", body = PageBinaryOrderBody), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_my_binary_orders(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
    Query(q): Query<ListMyBinaryOrdersQuery>,
) -> HttpResult<Json<PageBinaryOrderBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(AppError::validation([FieldError::new(
            "query.first",
            "expected number between 1 and 100",
        )])
        .into());
    }
    let filter = MyBinaryOrdersFilter {
        book: match q.book.unwrap_or(BookChoice::Real) {
            BookChoice::Real => "real",
            BookChoice::Paper => "paper",
        }
        .to_owned(),
        symbol: q.symbol.filter(|s| !s.is_empty()),
        status: q.status.map(|s| s.as_str().to_owned()),
    };
    let page = cases
        .my_binary_orders(
            Uuid::parse_str(&m.user_id).map_err(AppError::internal)?,
            &filter,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(page.into()))
}

// Tested on the booted app in `crates/app/tests/binary_http.rs` (`my_binary_orders_http`).
