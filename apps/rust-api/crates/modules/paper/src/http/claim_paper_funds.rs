//! `claimPaperFunds`: `POST /v1/paper/claim` (PAP-1).

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_http::{HttpResult, Json, MemberAuth};

use super::paper_account::{PaperAccountOutputBody, member_id};
use crate::app::UseCases;

#[utoipa::path(
    post,
    path = "/paper/claim",
    operation_id = "claimPaperFunds",
    tag = "paper",
    summary = "Claim 10 000 paper USDT, once per 24 hours",
    security(("memberBearer" = [])),
    responses((status = 200, description = "OK", body = PaperAccountOutputBody))
)]
pub(super) async fn claim_paper_funds(
    State(cases): State<Arc<UseCases>>,
    MemberAuth(m): MemberAuth,
) -> HttpResult<Json<PaperAccountOutputBody>> {
    let out = cases.claim_paper_funds(member_id(&m.user_id)?).await?;
    Ok(Json(out.into()))
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: http: POST /v1/paper/claim answers its contract and the problem codes"]
    fn claim_paper_funds_http() {}
}
