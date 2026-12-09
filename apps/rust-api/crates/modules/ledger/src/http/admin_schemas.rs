//! What the staff ledger operations share (XAD-31): the staff id, the audit meta, the run, drift
//! and adjustment bodies.

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::Page;
use oxb_kernel_http::{AdminPrincipal, PageInfoBody, RequestContext};
use oxb_mod_ledger_port::{Side, Uuid};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

use crate::app::Meta;
use crate::domain::adjustment::{Adjustment, AdjustmentStatus};
use crate::domain::reconcile::{Drift, Run};
use crate::domain::sql;

/// The audit meta of a staff request.
pub fn meta(ctx: RequestContext) -> Meta {
    Meta {
        ip: ctx.client.ip,
        user_agent: ctx.client.user_agent,
        request_id: ctx.request_id,
    }
}

/// The signed-in staff account id.
pub fn staff_id(admin: &AdminPrincipal) -> Result<Uuid, AppError> {
    admin
        .admin_id
        .parse()
        .map_err(|_| AppError::internal("admin id is not a uuid"))
}

fn book_label(b: oxb_mod_ledger_port::Book) -> String {
    sql::book(b).to_owned()
}

// A reconciliation run (LED-50).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerReconciliationRun)]
pub struct ReconciliationRunBody {
    #[schema(format = Uuid)]
    id: String,
    /// `schedule` or `staff`
    trigger: String,
    #[schema(format = Uuid, required = true)]
    requested_by: Option<String>,
    /// `queued`, `running`, `ok`, `drift` or `failed`
    status: String,
    drift_count: i32,
    #[schema(required = true)]
    error: Option<String>,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    started_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    finished_at: Option<DateTime<Utc>>,
}

impl From<Run> for ReconciliationRunBody {
    fn from(r: Run) -> Self {
        Self {
            id: r.id.to_string(),
            trigger: r.trigger.label().to_owned(),
            requested_by: r.requested_by.map(|u| u.to_string()),
            status: r.status.label().to_owned(),
            drift_count: r.drift_count,
            error: r.error,
            created_at: r.created_at,
            started_at: r.started_at,
            finished_at: r.finished_at,
        }
    }
}

// A page of reconciliation runs (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLedgerReconciliationRun)]
pub struct PageReconciliationRunBody {
    #[schema(nullable = true)]
    data: Vec<ReconciliationRunBody>,
    page_info: PageInfoBody,
}

impl PageReconciliationRunBody {
    pub fn of(page: Page<Run>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}

// One mismatch a run recorded (LED-53): `drift = actual − expected`, minor units as digits.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerReconciliationDrift)]
pub struct DriftBody {
    /// `book_net`, `balance_cache` or `locked_holds`
    check: String,
    #[schema(format = Uuid)]
    asset_id: String,
    book: String,
    #[schema(format = Uuid, required = true)]
    account_id: Option<String>,
    expected: String,
    actual: String,
    drift: String,
}

impl From<Drift> for DriftBody {
    fn from(d: Drift) -> Self {
        Self {
            check: d.check.label().to_owned(),
            asset_id: d.asset_id.to_string(),
            book: book_label(d.book),
            account_id: d.account_id.map(|u| u.to_string()),
            expected: d.expected.to_string(),
            actual: d.actual.to_string(),
            drift: d.drift().to_string(),
        }
    }
}

// The direction of an adjustment: `credit` raises the member's available balance.
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LedgerAdjustmentSide)]
pub enum SideChoice {
    Credit,
    Debit,
}

impl From<SideChoice> for Side {
    fn from(s: SideChoice) -> Self {
        match s {
            SideChoice::Credit => Side::Credit,
            SideChoice::Debit => Side::Debit,
        }
    }
}

// Where an adjustment is (XAD-31).
#[derive(Debug, Clone, Copy, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
#[schema(as = LedgerAdjustmentStatus)]
pub enum StatusChoice {
    Pending,
    Approved,
    Rejected,
}

impl From<StatusChoice> for AdjustmentStatus {
    fn from(s: StatusChoice) -> Self {
        match s {
            StatusChoice::Pending => AdjustmentStatus::Pending,
            StatusChoice::Approved => AdjustmentStatus::Approved,
            StatusChoice::Rejected => AdjustmentStatus::Rejected,
        }
    }
}

// A four-eyes adjustment (XAD-31).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerAdjustment)]
pub struct AdjustmentBody {
    #[schema(format = Uuid)]
    id: String,
    #[schema(format = Uuid)]
    member_id: String,
    #[schema(format = Uuid)]
    asset_id: String,
    book: String,
    wallet_type: String,
    /// `credit` raises the member's available balance, `debit` lowers it
    side: String,
    /// Minor units, as digits
    amount: String,
    reason: String,
    /// `pending`, `approved` or `rejected`
    status: String,
    #[schema(format = Uuid)]
    requested_by: String,
    #[schema(format = Uuid, required = true)]
    decided_by: Option<String>,
    #[schema(required = true)]
    decision_note: Option<String>,
    /// The posted `adjustment` entry, once approved
    #[schema(format = Uuid, required = true)]
    entry_id: Option<String>,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    decided_at: Option<DateTime<Utc>>,
}

impl From<Adjustment> for AdjustmentBody {
    fn from(a: Adjustment) -> Self {
        Self {
            id: a.id.to_string(),
            member_id: a.member_id.to_string(),
            asset_id: a.asset_id.to_string(),
            book: book_label(a.book),
            wallet_type: sql::wallet_type(a.wallet_type).to_owned(),
            side: sql::side(a.side).to_owned(),
            amount: a.amount.to_string(),
            reason: a.reason,
            status: a.status.label().to_owned(),
            requested_by: a.requested_by.to_string(),
            decided_by: a.decided_by.map(|u| u.to_string()),
            decision_note: a.decision_note,
            entry_id: a.entry_id.map(|u| u.to_string()),
            created_at: a.created_at,
            decided_at: a.decided_at,
        }
    }
}

// The response of an adjustment write.
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerAdjustmentResponse)]
pub struct AdjustmentResponse {
    pub adjustment: AdjustmentBody,
}

impl From<Adjustment> for AdjustmentResponse {
    fn from(a: Adjustment) -> Self {
        Self {
            adjustment: a.into(),
        }
    }
}

// The body of approve / reject: an optional note for the audit trail.
#[derive(Debug, Default, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = LedgerAdjustmentDecisionRequest)]
pub struct LedgerAdjustmentDecisionRequest {
    /// Up to 500 characters
    #[serde(default)]
    pub note: Option<String>,
}

// A page of adjustments (ENG-61).
#[derive(Debug, Serialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[schema(as = PageLedgerAdjustment)]
pub struct PageAdjustmentBody {
    #[schema(nullable = true)]
    data: Vec<AdjustmentBody>,
    page_info: PageInfoBody,
}

impl PageAdjustmentBody {
    pub fn of(page: Page<Adjustment>) -> Self {
        Self {
            data: page.data.into_iter().map(Into::into).collect(),
            page_info: page.page_info.into(),
        }
    }
}
