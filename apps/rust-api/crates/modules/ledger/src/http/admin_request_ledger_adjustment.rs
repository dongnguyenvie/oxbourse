//! `adminRequestLedgerAdjustment`: `POST /v1/admin/ledger/adjustments` (XAD-31).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, RequestContext};
use serde::Deserialize;
use utoipa::ToSchema;

use super::admin_schemas::{AdjustmentOutputBody, SideChoice, meta, staff_id};
use super::schemas::{BookChoice, WalletChoice, amount, uuid};
use crate::app::{RequestAdjustmentInput, UseCases};

// The body of `adminRequestLedgerAdjustment`.
#[derive(Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = AdminRequestLedgerAdjustmentInput)]
pub struct AdminRequestLedgerAdjustmentInputBody {
    #[schema(format = Uuid)]
    member_id: String,
    #[schema(format = Uuid)]
    asset_id: String,
    book: BookChoice,
    wallet_type: WalletChoice,
    side: SideChoice,
    /// Minor units > 0, as digits
    amount: String,
    /// Why, 1 to 500 characters (kept in the audit log)
    reason: String,
}

#[utoipa::path(
    post,
    path = "/admin/ledger/adjustments",
    operation_id = "adminRequestLedgerAdjustment",
    tag = "admin-ledger",
    summary = "Request an adjustment a second staff member approves",
    security(("adminBearer" = [])),
    request_body = AdminRequestLedgerAdjustmentInputBody,
    responses((status = 200, description = "OK", body = AdjustmentOutputBody))
)]
pub(super) async fn admin_request_ledger_adjustment(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Json(body): Json<AdminRequestLedgerAdjustmentInputBody>,
) -> HttpResult<Json<AdjustmentOutputBody>> {
    let meta = meta(ctx);
    cases
        .require(
            &admin,
            &meta,
            "adminRequestLedgerAdjustment",
            PermissionKey::ExchangeLedgerAdjust,
        )
        .await?;
    let input = RequestAdjustmentInput {
        member_id: uuid("body.memberId", &body.member_id)?,
        asset_id: uuid("body.assetId", &body.asset_id)?,
        book: body.book.into(),
        wallet_type: body.wallet_type.into(),
        side: body.side.into(),
        amount: amount("body.amount", &body.amount)?,
        reason: body.reason,
    };
    let a = cases
        .request_ledger_adjustment(staff_id(&admin)?, input, &meta)
        .await?;
    Ok(Json(a.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-3.11: http: POST /v1/admin/ledger/adjustments records a pending adjustment"]
    fn admin_request_ledger_adjustment_http() {}
}
