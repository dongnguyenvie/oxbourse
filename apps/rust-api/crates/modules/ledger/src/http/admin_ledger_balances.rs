//! `adminLedgerBalances`: `GET /v1/admin/ledger/balances` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use oxb_mod_ledger_port::Book;
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::meta;
use super::list_balances::PageLedgerBalanceBody;
use super::schemas::{BookChoice, WalletChoice, given, invalid, uuid};
use crate::app::{ListBalancesFilter, UseCases};

// The query of `adminLedgerBalances`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLedgerBalancesQuery {
    /// The member whose balances are read
    #[serde(rename = "memberId")]
    #[param(format = Uuid)]
    member_id: String,
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 50)]
    first: i64,
    /// endCursor of the previous page
    #[serde(default)]
    after: Option<String>,
    /// Real money (default) or paper trading
    #[serde(default)]
    #[param(inline)]
    book: Option<BookChoice>,
    #[serde(default, rename = "walletType")]
    #[param(inline)]
    wallet_type: Option<WalletChoice>,
    #[serde(default, rename = "assetId")]
    #[param(format = Uuid)]
    asset_id: Option<String>,
}

fn default_first() -> i64 {
    50
}

#[utoipa::path(
    get,
    path = "/admin/ledger/balances",
    operation_id = "adminLedgerBalances",
    tag = "admin-ledger",
    summary = "A member's balances per asset and wallet",
    security(("adminBearer" = [])),
    params(AdminLedgerBalancesQuery),
    responses((status = 200, description = "OK", body = PageLedgerBalanceBody))
)]
pub(super) async fn admin_ledger_balances(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminLedgerBalancesQuery>,
) -> HttpResult<Json<PageLedgerBalanceBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLedgerBalances",
            PermissionKey::ExchangeLedgerRead,
        )
        .await?;
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let member_id = uuid("query.memberId", &q.member_id)?;
    let filter = ListBalancesFilter {
        book: q.book.map_or(Book::Real, Into::into),
        wallet_type: q.wallet_type.map(Into::into),
        asset_id: given(q.asset_id)
            .map(|a| uuid("query.assetId", &a))
            .transpose()?,
    };
    let page = cases
        .list_balances(
            member_id,
            &filter,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageLedgerBalanceBody::of(page)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: GET /v1/admin/ledger/balances needs exchange:ledger_read"]
    fn admin_ledger_balances_http() {}
}
