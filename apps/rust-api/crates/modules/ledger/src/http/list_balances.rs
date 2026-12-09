//! `listBalances`: `GET /v1/ledger/balances`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::paging::Page;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use oxb_mod_ledger_port::Book;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{BookChoice, WalletChoice, given, invalid, member_id, uuid};
use crate::app::{ListBalances, ListBalancesFilter, UseCases};

const FIRST_MAX: i64 = 100;

// The query of `listBalances`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListBalancesQuery {
    /// Page size
    #[serde(default = "default_first")]
    #[param(minimum = 1, maximum = 100, default = 20)]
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
    20
}

// One balance: an asset in a wallet, in minor units.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerBalance)]
pub struct LedgerBalanceBody {
    #[schema(format = Uuid)]
    asset_id: String,
    book: String,
    wallet_type: String,
    /// Spendable minor units, as digits
    available: String,
    /// Minor units held by open orders and positions, as digits
    locked: String,
}

impl From<ListBalances> for LedgerBalanceBody {
    fn from(r: ListBalances) -> Self {
        Self {
            asset_id: r.asset_id.to_string(),
            book: r.book,
            wallet_type: r.wallet_type,
            available: r.available,
            locked: r.locked,
        }
    }
}

// The response of `listBalances`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLedgerBalance)]
pub struct PageLedgerBalanceBody {
    #[schema(nullable = true)]
    data: Vec<LedgerBalanceBody>,
    page_info: PageInfoBody,
}

impl PageLedgerBalanceBody {
    /// The body of a balances page (also `adminLedgerBalances`).
    pub(super) fn of(page: Page<ListBalances>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/ledger/balances",
    operation_id = "listBalances",
    tag = "ledger",
    summary = "The member's balances per asset and wallet",
    security(("memberBearer" = [])),
    params(ListBalancesQuery),
    responses((status = 200, description = "OK", body = PageLedgerBalanceBody))
)]
pub(super) async fn list_balances(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListBalancesQuery>,
) -> HttpResult<Json<PageLedgerBalanceBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let asset_id = given(q.asset_id)
        .map(|a| uuid("query.assetId", &a))
        .transpose()?;
    let filter = ListBalancesFilter {
        book: q.book.map_or(Book::Real, Into::into),
        wallet_type: q.wallet_type.map(Into::into),
        asset_id,
    };
    let page = cases
        .list_balances(
            member_id(&auth)?,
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
    #[ignore = "test ticket: http: GET /v1/ledger/balances answers its contract and the problem codes"]
    fn list_balances_http() {}
}
