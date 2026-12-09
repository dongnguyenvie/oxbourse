//! `createTransfer`: `POST /v1/ledger/transfers`.

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use super::schemas::{BookChoice, WalletChoice, amount, idempotency_key, invalid, member_id, uuid};
use crate::app::{CreateTransferInput, UseCases};
use oxb_mod_ledger_port::Book;

// The body of `createTransfer` (LED-30).
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateTransferBody {
    /// The ledger asset (WAL-3)
    #[schema(format = Uuid)]
    asset_id: String,
    /// Minor units of the asset's scale, as digits, > 0
    #[schema(pattern = r"^[0-9]{1,38}$")]
    amount: String,
    /// The wallet the funds leave
    #[schema(inline)]
    from: WalletChoice,
    /// The wallet the funds reach; not the same as `from`
    #[schema(inline)]
    to: WalletChoice,
    /// Real money (default) or paper trading
    #[serde(default)]
    #[schema(nullable = false)]
    book: Option<BookChoice>,
}

// The response of `createTransfer`.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CreateTransferOutputBody {
    /// The `transfer` journal entry
    #[schema(format = Uuid)]
    entry_id: String,
    /// Unix milliseconds
    #[schema(format = Int64)]
    created_at_unix_ms: i64,
    /// True when the `Idempotency-Key` was used before: this is the first result (LED-20)
    replayed: bool,
}

#[utoipa::path(
    post,
    path = "/ledger/transfers",
    operation_id = "createTransfer",
    tag = "ledger",
    summary = "Move available funds between the member's own wallets",
    security(("memberBearer" = [])),
    params(("Idempotency-Key" = String, Header, description = "1 to 128 printable ASCII characters; a repeat returns the first result (XAP-2)")),
    request_body = CreateTransferBody,
    responses((status = 200, description = "OK", body = CreateTransferOutputBody))
)]
pub(super) async fn create_transfer(
    State(cases): State<Arc<UseCases>>,
    auth: MemberAuth,
    headers: HeaderMap,
    Json(body): Json<CreateTransferBody>,
) -> HttpResult<Json<CreateTransferOutputBody>> {
    let key = idempotency_key(&headers)?;
    let amount = amount("body.amount", &body.amount)?;
    if amount.minor() <= 0 {
        return Err(invalid("body.amount", "expected an amount > 0").into());
    }
    let out = cases
        .create_transfer(CreateTransferInput {
            member_id: member_id(&auth)?,
            asset_id: uuid("body.assetId", &body.asset_id)?,
            book: body.book.map_or(Book::Real, Into::into),
            from: body.from.into(),
            to: body.to.into(),
            amount,
            idempotency_key: key,
        })
        .await?;
    Ok(Json(CreateTransferOutputBody {
        entry_id: out.entry_id.to_string(),
        created_at_unix_ms: out.created_at_unix_ms,
        replayed: out.replayed,
    }))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/ledger/transfers answers its contract and the problem codes"]
    fn create_transfer_http() {}
}
