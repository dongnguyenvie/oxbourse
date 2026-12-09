//! `listLedgerEntries`: `GET /v1/ledger/entries`.

use std::sync::Arc;

use axum::extract::State;
use chrono::{DateTime, Utc};
use oxb_kernel_core::PageInput;
use oxb_kernel_core::paging::Page;
use oxb_kernel_http::{HttpResult, Json, MemberAuth, PageInfoBody, Query};
use oxb_mod_ledger_port::Book;
use serde::{Deserialize, Serialize};
use utoipa::{IntoParams, ToSchema};

use super::schemas::{BookChoice, KindChoice, WalletChoice, given, invalid, member_id, uuid};
use crate::app::{ListLedgerEntries, ListLedgerEntriesFilter, UseCases};

const FIRST_MAX: i64 = 100;

// The query of `listLedgerEntries`; an empty string is no filter.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ListLedgerEntriesQuery {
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
    20
}

// One posting of the member's history with its entry.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerHistoryItem)]
pub struct LedgerHistoryItemBody {
    #[schema(format = Uuid)]
    id: String,
    #[schema(format = Uuid)]
    entry_id: String,
    kind: String,
    #[schema(required = true)]
    reference: Option<String>,
    #[schema(format = Uuid)]
    asset_id: String,
    wallet_type: String,
    sub_balance: String,
    /// `debit` or `credit`
    side: String,
    /// Minor units, as digits
    amount: String,
    created_at: DateTime<Utc>,
}

impl From<ListLedgerEntries> for LedgerHistoryItemBody {
    fn from(r: ListLedgerEntries) -> Self {
        Self {
            id: r.id.to_string(),
            entry_id: r.entry_id.to_string(),
            kind: r.kind,
            reference: r.reference,
            asset_id: r.asset_id.to_string(),
            wallet_type: r.wallet_type,
            sub_balance: r.sub_balance,
            side: r.side,
            amount: r.amount,
            created_at: r.created_at,
        }
    }
}

// The response of `listLedgerEntries`: a page (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLedgerHistoryItem)]
pub struct PageLedgerHistoryItemBody {
    #[schema(nullable = true)]
    data: Vec<LedgerHistoryItemBody>,
    page_info: PageInfoBody,
}

impl PageLedgerHistoryItemBody {
    /// The body of a history page (also `adminLedgerEntries`).
    pub(super) fn of(page: Page<ListLedgerEntries>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}

#[utoipa::path(
    get,
    path = "/ledger/entries",
    operation_id = "listLedgerEntries",
    tag = "ledger",
    summary = "The member's ledger history, newest first",
    security(("memberBearer" = [])),
    params(ListLedgerEntriesQuery),
    responses((status = 200, description = "OK", body = PageLedgerHistoryItemBody))
)]
pub(super) async fn list_ledger_entries(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    Query(q): Query<ListLedgerEntriesQuery>,
) -> HttpResult<Json<PageLedgerHistoryItemBody>> {
    if !(1..=FIRST_MAX).contains(&q.first) {
        return Err(invalid("query.first", "expected number between 1 and 100").into());
    }
    let asset_id = given(q.asset_id)
        .map(|a| uuid("query.assetId", &a))
        .transpose()?;
    let filter = ListLedgerEntriesFilter {
        book: q.book.map_or(Book::Real, Into::into),
        asset_id,
        wallet_type: q.wallet_type.map(Into::into),
        kind: q.kind.map(Into::into),
    };
    let page = cases
        .list_ledger_entries(
            member_id(&auth)?,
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
    #[ignore = "test ticket: http: GET /v1/ledger/entries answers its contract and the problem codes"]
    fn list_ledger_entries_http() {}
}
