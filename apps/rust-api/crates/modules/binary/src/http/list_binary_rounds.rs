//! `listBinaryRounds`: `GET /v1/binary/rounds` (BIN-16).

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::paging::Page;
use oxb_kernel_core::{AppError, FieldError, PageInput};
use oxb_kernel_http::{HttpResult, Json, PageInfoBody, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use crate::app::{BinaryRoundsFilter, RoundView, UseCases};

const FIRST_MAX: i64 = 100;

/// The status of a round (BIN-18).
#[derive(Debug, Clone, Copy, Deserialize, Serialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = BinaryRoundStatus)]
pub enum RoundStatusChoice {
    Scheduled,
    Open,
    Locked,
    Settling,
    Settled,
    Void,
}

impl RoundStatusChoice {
    fn as_str(self) -> &'static str {
        match self {
            Self::Scheduled => "scheduled",
            Self::Open => "open",
            Self::Locked => "locked",
            Self::Settling => "settling",
            Self::Settled => "settled",
            Self::Void => "void",
        }
    }
}

// The query of `listBinaryRounds`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListBinaryRoundsQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// A symbol code such as `BTC-USDT-1M`
    #[serde(default)]
    symbol: Option<String>,
    #[serde(default)]
    #[param(inline)]
    status: Option<RoundStatusChoice>,
}

use oxb_kernel_core::paging::default_first;

/// A round with its boundaries, prices and stake totals (BIN-2, BIN-3); also the data of the
/// realtime stream `binary.round.<SYMBOL>`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = BinaryRound)]
pub struct BinaryRoundBody {
    #[schema(format = Uuid)]
    id: String,
    /// The symbol code, e.g. `BTC-USDT-1M`
    symbol: String,
    /// `scheduled`, `open`, `locked`, `settling`, `settled` or `void`
    status: String,
    /// Betting opens
    opens_at: DateTime<Utc>,
    /// Betting closes; the open price is the index here
    locks_at: DateTime<Utc>,
    /// The close price is the index here
    settles_at: DateTime<Utc>,
    /// The payout rate copied at open, e.g. `0.8500`
    payout_rate: String,
    /// Decimal string, set at lock
    #[schema(required = true)]
    open_price: Option<String>,
    /// The index tick that priced the lock (MKD-4)
    #[schema(required = true)]
    open_tick_id: Option<String>,
    /// Decimal string, set at settle
    #[schema(required = true)]
    close_price: Option<String>,
    /// The index tick that priced the settle (MKD-4)
    #[schema(required = true)]
    close_tick_id: Option<String>,
    /// Σ UP stakes of the real book only (BIN-15), minor units of the quote asset
    up_stake: String,
    /// Σ DOWN stakes of the real book only (BIN-15), minor units of the quote asset
    down_stake: String,
}

impl From<RoundView> for BinaryRoundBody {
    fn from(r: RoundView) -> Self {
        Self {
            id: r.id.to_string(),
            symbol: r.symbol_code,
            status: r.status,
            opens_at: r.opens_at,
            locks_at: r.locks_at,
            settles_at: r.settles_at,
            payout_rate: r.payout_rate,
            open_price: r.open_price,
            open_tick_id: r.open_tick_id,
            close_price: r.close_price,
            close_tick_id: r.close_tick_id,
            up_stake: r.up_stake,
            down_stake: r.down_stake,
        }
    }
}

// The response of `listBinaryRounds`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageBinaryRound)]
pub struct PageBinaryRoundBody {
    #[schema(nullable = true)]
    data: Vec<BinaryRoundBody>,
    page_info: PageInfoBody,
}

impl From<Page<RoundView>> for PageBinaryRoundBody {
    fn from(page: Page<RoundView>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}

fn given(s: Option<String>) -> Option<String> {
    s.filter(|v| !v.is_empty())
}

#[utoipa::path(
    get,
    path = "/binary/rounds",
    operation_id = "listBinaryRounds",
    tag = "binary",
    summary = "Binary rounds, newest first: the next, the open one, then the history",
    params(ListBinaryRoundsQuery),
    responses((status = 200, description = "OK", body = PageBinaryRoundBody), oxb_kernel_http::openapi::ValidationFailed)
)]
pub(super) async fn list_binary_rounds(
    State(cases): State<Arc<UseCases>>,
    Query(q): Query<ListBinaryRoundsQuery>,
) -> HttpResult<Json<PageBinaryRoundBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(AppError::validation([FieldError::new(
            "query.first",
            "expected number between 1 and 100",
        )])
        .into());
    }
    let filter = BinaryRoundsFilter {
        symbol: given(q.symbol),
        status: q.status.map(|s| s.as_str().to_owned()),
    };
    let page = cases
        .binary_rounds(
            &filter,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(page.into()))
}

// Tested on the booted app in `crates/app/tests/binary_http.rs` (`binary_rounds_http`).
