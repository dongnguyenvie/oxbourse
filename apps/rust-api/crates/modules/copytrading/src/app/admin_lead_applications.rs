use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::PermissionKey;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_kernel_http::AdminPrincipal;
use uuid::Uuid;

use super::{Application, Meta, UseCases};
use crate::infra::moderation::{self, AdminApplicationRow, Position};

/// One lead application in the staff queue (CPY-50).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminLeadApplication {
    pub member_id: Uuid,
    pub application: Application,
    /// The staff account that decided it.
    pub decided_by: Option<Uuid>,
}

impl From<AdminApplicationRow> for AdminLeadApplication {
    fn from(r: AdminApplicationRow) -> Self {
        Self {
            member_id: r.application.member_id,
            decided_by: r.decided_by,
            application: r.application.into(),
        }
    }
}

/// What `adminListLeadApplications` returns.
pub type AdminLeadApplications = Page<AdminLeadApplication>;

pub(crate) fn position(cursor: &str) -> Result<Position, AppError> {
    paging::decode::<(DateTime<Utc>, Uuid)>(cursor)
}

impl UseCases {
    /// The applications, newest first, of one status or all (CPY-50).
    ///
    /// # Errors
    /// 403 `PERMISSION_REQUIRED`, `INVALID_CURSOR`, a database error.
    pub async fn admin_lead_applications(
        &self,
        admin: &AdminPrincipal,
        meta: &Meta,
        status: Option<&str>,
        input: &PageInput,
    ) -> Result<AdminLeadApplications, AppError> {
        self.require(
            admin,
            meta,
            "adminListLeadApplications",
            PermissionKey::ExchangeCopyWrite,
        )
        .await?;
        let after = input.after().map(position).transpose()?;
        let rows = moderation::list_applications(
            self.db.conn(),
            status,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(101),
        )
        .await?;
        let rows: Vec<AdminLeadApplication> = rows.into_iter().map(Into::into).collect();
        paging::build(rows, input, |r| {
            (r.application.created_at, r.application.id)
        })
    }
}

// Tested on Postgres in `crates/app/tests/copytrading_http.rs` (`lead_applications_and_their_review`, OXB-9.11).
