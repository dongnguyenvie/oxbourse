//! `adminLegalDocument`: `GET /v1/admin/legal-documents/{type}`.

use std::sync::Arc;

use axum::extract::State;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_http::{AdminAuth, HttpResult, Json, Path, Query, RequestContext};
use serde::Deserialize;
use utoipa::IntoParams;

use super::legal_document::LegalDocumentResponse;
use super::schemas::{LegalType, LocaleQuery, meta};
use crate::app::UseCases;

// The path of `adminLegalDocument`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Path)]
pub struct AdminLegalDocumentPath {
    #[param(inline)]
    r#type: LegalType,
}

// The query of `adminLegalDocument`.
#[derive(Debug, Deserialize, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct AdminLegalDocumentQuery {
    #[serde(default)]
    #[param(inline)]
    locale: LocaleQuery,
}

#[utoipa::path(
    get,
    path = "/admin/legal-documents/{type}",
    operation_id = "adminLegalDocument",
    tag = "admin-appconfig",
    summary = "Current legal document in a locale, as the console edits it (falls back to English)",
    security(("adminBearer" = [])),
    params(AdminLegalDocumentPath, AdminLegalDocumentQuery),
    responses((status = 200, description = "OK", body = LegalDocumentResponse), oxb_kernel_http::openapi::Unauthorized, oxb_kernel_http::openapi::PermissionRequired, oxb_kernel_http::openapi::ValidationFailed, oxb_kernel_http::openapi::NotFound)
)]
pub(super) async fn admin_legal_document(
    State(cases): State<Arc<UseCases>>,
    AdminAuth(admin): AdminAuth,
    ctx: RequestContext,
    Path(path): Path<AdminLegalDocumentPath>,
    Query(q): Query<AdminLegalDocumentQuery>,
) -> HttpResult<Json<LegalDocumentResponse>> {
    cases
        .require(
            &admin,
            &meta(ctx),
            "adminLegalDocument",
            PermissionKey::AppConfigWrite,
        )
        .await?;
    let document = cases
        .legal_document(path.r#type.into(), q.locale.into())
        .await?;
    Ok(Json(LegalDocumentResponse {
        document: document.map(Into::into),
    }))
}
