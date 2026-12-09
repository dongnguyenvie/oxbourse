//! `getFuturesMarginType`: `GET /v1/futures/margin-type`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, Query};
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{MarginTypeBody, member_id, required_symbol};
use crate::app::UseCases;
use crate::domain::MarginType;

// The query of `getFuturesMarginType`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct GetFuturesMarginTypeQuery {
    /// The perp market, e.g. `BTCUSDTPERP`
    #[param(pattern = r"^[A-Z0-9]{1,20}$")]
    symbol: String,
}

// The member's margin type on a perp market (RSK-51).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = FuturesMarginTypeSetting)]
pub struct GetFuturesMarginTypeOutputBody {
    symbol: String,
    /// ISOLATED (the default) or CROSS
    margin_type: MarginTypeBody,
}

#[utoipa::path(
    get,
    path = "/futures/margin-type",
    operation_id = "getFuturesMarginType",
    tag = "futures",
    summary = "The member's margin type on a perp market: isolated (the default) or cross",
    security(("memberBearer" = [])),
    params(GetFuturesMarginTypeQuery),
    responses((status = 200, description = "OK", body = GetFuturesMarginTypeOutputBody))
)]
pub(super) async fn get_futures_margin_type(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<GetFuturesMarginTypeQuery>,
) -> HttpResult<Json<GetFuturesMarginTypeOutputBody>> {
    let symbol = required_symbol("query.symbol", q.symbol)?;
    let out = cases
        .get_futures_margin_type(member_id(&auth)?, &symbol)
        .await?;
    Ok(Json(GetFuturesMarginTypeOutputBody {
        symbol: out.symbol,
        margin_type: match out.margin_type {
            MarginType::Isolated => MarginTypeBody::Isolated,
            MarginType::Cross => MarginTypeBody::Cross,
        },
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: GET /v1/futures/margin-type answers its contract and the problem codes"]
    fn get_futures_margin_type_http() {}
}
