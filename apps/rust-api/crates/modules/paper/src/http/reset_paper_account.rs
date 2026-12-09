//! `resetPaperAccount`: `POST /v1/paper/reset` (PAP-1, PAP-6).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::paper_account::{PaperAccountOutputBody, member_id};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/paper/reset",
    operation_id = "resetPaperAccount",
    tag = "paper",
    summary = "Reset the paper book to the faucet amount",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = PaperAccountOutputBody))
)]
pub(super) async fn reset_paper_account(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<PaperAccountOutputBody>> {
    let out = cases.reset_paper_account(member_id(&m.user_id)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/paper/reset answers its contract and the problem codes"]
    fn reset_paper_account_http() {}
}
