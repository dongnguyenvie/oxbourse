//! `adminLedgerEntries`: `GET /v1/admin/ledger/entries` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::PageInput;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Query, RequestContext};
use oxb_mod_ledger_port::Book;
use serde::Deserialize;
use utoipa::IntoParams;

use super::admin_schemas::meta;
use super::list_ledger_entries::PageLedgerHistoryItemBody;
use super::schemas::{BookChoice, KindChoice, WalletChoice, given, invalid, uuid};
use crate::app::{ListLedgerEntriesFilter, UseCases};

// The query of `adminLedgerEntries`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLedgerEntriesQuery {
    /// The member whose postings are read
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
    #[serde(default, rename = "assetId")]
    #[param(format = Uuid)]
    asset_id: Option<String>,
    #[serde(default, rename = "walletType")]
    #[param(inline)]
    wallet_type: Option<WalletChoice>,
    #[serde(default)]
    #[param(inline)]
    kind: Option<KindChoice>,
}

fn default_first() -> i64 {
    50
}

#[utoipa::path(
    get,
    path = "/admin/ledger/entries",
    operation_id = "adminLedgerEntries",
    tag = "admin-ledger",
    summary = "A member's ledger postings, newest first",
    security(("adminBearer" = [])),
    params(AdminLedgerEntriesQuery),
    responses((status = 200, description = "OK", body = PageLedgerHistoryItemBody))
)]
pub(super) async fn admin_ledger_entries(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Query(q): Query<AdminLedgerEntriesQuery>,
) -> HttpResult<Json<PageLedgerHistoryItemBody>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLedgerEntries",
            PermissionKey::ExchangeLedgerRead,
        )
        .await?;
    if !(1..=100).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let member_id = uuid("query.memberId", &q.member_id)?;
    let filter = ListLedgerEntriesFilter {
        book: q.book.map_or(Book::Real, Into::into),
        asset_id: given(q.asset_id)
            .map(|a| uuid("query.assetId", &a))
            .transpose()?,
        wallet_type: q.wallet_type.map(Into::into),
        kind: q.kind.map(Into::into),
    };
    let page = cases
        .list_ledger_entries(
            member_id,
            &filter,
            &PageInput {
                first: q.first,
                after: q.after,
            },
        )
        .await?;
    Ok(Json(PageLedgerHistoryItemBody::of(page)))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: GET /v1/admin/ledger/entries needs exchange:ledger_read"]
    fn admin_ledger_entries_http() {}
}
