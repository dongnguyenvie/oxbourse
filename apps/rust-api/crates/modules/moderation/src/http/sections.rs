//! The "reports" block of the console member page, as the JSON the admin module embeds in the
//! member detail.

use std::sync::Arc;

use oxb_kernel_core::AppError;

use oxb_kernel_http::{ModuleRouter, OpenApiRouter};
use utoipa::openapi::{ComponentsBuilder, OpenApiBuilder};
use utoipa::{PartialSchema, ToSchema};

use super::queue_schemas::ReportsSectionBody;
use super::schemas::ActionBody;
use crate::app::UseCases;

/// Reads the "reports" block of a member.
pub struct ReportsSectionProvider {
    cases: Arc<UseCases>,
}

impl ReportsSectionProvider {
    pub(crate) fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// `{reports, made, flags}` of the member.
    pub async fn load(&self, user_id: &str) -> Result<serde_json::Value, AppError> {
        let view = self.cases.reports_section(user_id).await?;
        serde_json::to_value(ReportsSectionBody::from(view)).map_err(AppError::internal)
    }
}

/// The schemas the admin member detail refers to by name (`Action` and `ReportsSectionData` with
/// what they nest): no operation of this module answers them, so they are added to the contract
/// here (the admin module cannot depend on this one).
pub(crate) fn section_schemas() -> ModuleRouter {
    let mut all = Vec::new();
    ReportsSectionBody::schemas(&mut all);
    all.push((
        ReportsSectionBody::name().into_owned(),
        ReportsSectionBody::schema(),
    ));
    ActionBody::schemas(&mut all);
    all.push((ActionBody::name().into_owned(), ActionBody::schema()));
    let doc = OpenApiBuilder::new()
        .components(Some(
            ComponentsBuilder::new().schemas_from_iter(all).build(),
        ))
        .build();
    OpenApiRouter::with_openapi(doc)
}
