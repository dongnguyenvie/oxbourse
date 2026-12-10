use crate::domain::errors;
use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::{Application, UseCases};
use crate::infra;

/// The result of `getMyLeadApplication`.
pub type GetMyLeadApplication = Application;

impl UseCases {
    /// The member's latest application with its status and the staff reason (CPY-1, CPY-50).
    ///
    /// # Errors
    /// 404 when the member never applied, a database error.
    pub async fn get_my_lead_application(
        &self,
        member_id: Uuid,
    ) -> Result<GetMyLeadApplication, AppError> {
        infra::latest_application(self.db.conn(), member_id)
            .await?
            .map(Application::from)
            .ok_or_else(errors::no_lead_application)
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
