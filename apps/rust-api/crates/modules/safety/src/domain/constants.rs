//! The numbers of the safety spec.

use std::time::Duration;

use oxb_kernel_core::enums::{ReportReason, ReportStatus};

/// The queue lane of this module's listeners (ENG-476).
pub const LANE: &str = "safety";

/// 24 h.
pub const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// Report statuses that count toward auto-hide and are merged into by SAF-11.
pub const OPEN_REPORT_STATUSES: [ReportStatus; 2] = [ReportStatus::Open, ReportStatus::InReview];

/// Reasons that put a report at URGENT (moderation.md Queues, SAF-35).
pub const URGENT_REASONS: [ReportReason; 2] = [ReportReason::Underage, ReportReason::Harassment];

/// A repeat report inside it joins the open one (SAF-11): 30 days.
pub const REPORT_MERGE_WINDOW: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Messages copied into a snapshot (SAF-12).
pub const EVIDENCE_MESSAGES: i64 = 50;
/// The longest note on a report.
pub const DETAILS_MAX: usize = 500;
/// Distinct trusted reporters within [`AUTO_HIDE_WINDOW`] hide a profile (SAF-18).
pub const AUTO_HIDE_REPORTERS: i64 = 3;
/// 30 days.
pub const AUTO_HIDE_WINDOW: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// Reports dismissed as not_a_violation within [`LOW_TRUST_WINDOW`] make a reporter low trust
/// (SAF-17).
pub const LOW_TRUST_DISMISSED: i64 = 5;
/// 30 days.
pub const LOW_TRUST_WINDOW: Duration = Duration::from_secs(30 * 24 * 60 * 60);

/// Reasons of an auto-hide.
pub const AUTO_HIDE_UNDERAGE: &str = "underage";
pub const AUTO_HIDE_REPORTS: &str = "reports";
