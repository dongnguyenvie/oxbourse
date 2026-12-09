//! `adminResolveReport` (MOD-15, MOD-31): dismisses one report, or applies a sanction and closes
//! every open report on the target in the same transaction. Refused while another moderator holds
//! the report (MOD-12).

use oxb_kernel_core::enums::{ModerationActionType, ReportDecision};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Tx;
use serde_json::json;

use super::act::ReportClose;
use super::audit::Entry;
use super::reports::{AUDIT_REPORT_RESOLVE, ENTITY_REPORT, is_open};
use super::{ActInput, Meta, ReportItem, UseCases};
use crate::domain::{Action, ITEM_REPORT, NOTE_MIN, ReportRow};

/// The sanction of an ACTION decision.
#[derive(Debug, Clone)]
pub struct SanctionInput {
    pub kind: ModerationActionType,
    pub reason: String,
    pub days: Option<i64>,
}

/// Closes a report (MOD-15, MOD-31).
#[derive(Debug, Clone)]
pub struct ResolveReportInput {
    pub report_id: String,
    pub decision: ReportDecision,
    /// Empty means `NO_ACTION`.
    pub dismiss_reason: Option<String>,
    pub note: String,
    pub action: Option<SanctionInput>,
}

impl UseCases {
    /// Resolves the report and returns it as the queue shows it.
    pub async fn admin_resolve_report(
        &self,
        actor_id: &str,
        input: ResolveReportInput,
        meta: &Meta,
    ) -> Result<ReportItem, AppError> {
        let reports = &self.consumers.reports;
        let r = reports
            .report(self.db.conn(), &input.report_id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        if !is_open(&r.status) {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        let note = input.note.trim().to_owned();
        if note.chars().count() < NOTE_MIN {
            return Err(AppError::bad_request(codes::NOTE_REQUIRED, ""));
        }
        self.assert_free(
            self.db.conn(),
            actor_id,
            ITEM_REPORT,
            std::slice::from_ref(&r.id),
        )
        .await?;
        if input.decision == ReportDecision::Dismiss {
            self.dismiss_report(actor_id, &r, input.dismiss_reason.as_deref(), &note, meta)
                .await?;
        } else {
            self.sanction_report(actor_id, &r, input.action, &note, meta)
                .await?;
        }
        let updated = reports
            .report(self.db.conn(), &r.id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        Ok(self.report_items(&[updated]).await?.remove(0))
    }

    /// Closes the one report; the target's auto-hide lifts when no open report is left.
    async fn dismiss_report(
        &self,
        actor_id: &str,
        r: &ReportRow,
        reason: Option<&str>,
        note: &str,
        meta: &Meta,
    ) -> Result<(), AppError> {
        let resolution = reason.filter(|s| !s.is_empty()).unwrap_or("NO_ACTION");
        let mut tx = self.db.begin().await?;
        let res = async {
            let closed = self
                .consumers
                .reports
                .close_report(
                    tx.conn(),
                    &r.id,
                    "DISMISSED",
                    resolution,
                    actor_id,
                    self.clock.now(),
                )
                .await?;
            if !closed {
                return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
            }
            self.repo
                .drop_claims(tx.conn(), ITEM_REPORT, std::slice::from_ref(&r.id))
                .await?;
            Ok(())
        }
        .await;
        match res {
            Ok(()) => tx.commit().await?,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e);
            }
        }
        self.record_quietly(
            meta,
            Entry {
                actor_id: Some(actor_id),
                action: AUDIT_REPORT_RESOLVE,
                entity: ENTITY_REPORT,
                entity_id: r.id.clone(),
                target_user_id: Some(&r.reported_id),
                before: Some(json!({ "status": r.status })),
                after: Some(json!({
                    "status": "DISMISSED",
                    "resolution": resolution,
                    "note": note,
                    "reportedId": r.reported_id,
                })),
            },
        )
        .await;
        if let Ok(0) = self
            .consumers
            .reports
            .count_open_reports(self.db.conn(), &r.reported_id)
            .await
        {
            self.lift_auto_hide(&r.reported_id, "DISMISS").await;
        }
        Ok(())
    }

    /// Takes the action and closes every open report on the target with it (MOD-17).
    async fn sanction_report(
        &self,
        actor_id: &str,
        r: &ReportRow,
        action: Option<SanctionInput>,
        note: &str,
        meta: &Meta,
    ) -> Result<(), AppError> {
        let a = action.ok_or_else(|| AppError::bad_request(codes::ACTION_REQUIRED, ""))?;
        let input = ActInput {
            user_id: r.reported_id.clone(),
            kind: a.kind,
            reason: a.reason,
            note: note.to_owned(),
            days: a.days,
            actor_id: Some(actor_id.to_owned()),
            report_id: Some(r.id.clone()),
        };
        let close = ReportClose {
            report_id: r.id.clone(),
            reported_id: r.reported_id.clone(),
            actor_id: actor_id.to_owned(),
        };
        let (taken, closed) = self.act_closing(input, meta, None, Some(&close)).await?;
        self.record_quietly(
            meta,
            Entry {
                actor_id: Some(actor_id),
                action: AUDIT_REPORT_RESOLVE,
                entity: ENTITY_REPORT,
                entity_id: r.id.clone(),
                target_user_id: Some(&r.reported_id),
                before: Some(json!({ "status": r.status })),
                after: Some(json!({
                    "status": "ACTIONED",
                    "resolution": taken.r#type,
                    "actionId": taken.id,
                    "note": note,
                    "reportedId": r.reported_id,
                    "closedReportIds": closed,
                })),
            },
        )
        .await;
        Ok(())
    }

    /// Closes every open report on the target with the action and drops their claims, inside the
    /// decision's transaction; the report being resolved must still be open (MOD-17).
    pub(super) async fn close_report_set(
        &self,
        tx: &mut Tx<'_>,
        r: &ReportClose,
        action: &Action,
    ) -> Result<Vec<String>, AppError> {
        let open = self
            .consumers
            .reports
            .open_reports_of_target(tx.conn(), &r.reported_id)
            .await?;
        let ids: Vec<String> = open.iter().map(|o| o.id.clone()).collect();
        if !ids.contains(&r.report_id) {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        self.consumers
            .reports
            .close_reports(
                tx.conn(),
                &ids,
                "ACTIONED",
                &action.r#type,
                &r.actor_id,
                self.clock.now(),
            )
            .await?;
        self.repo.drop_claims(tx.conn(), ITEM_REPORT, &ids).await?;
        Ok(ids)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::{ModerationActionType as T, ReportDecision};

    use super::{ResolveReportInput, SanctionInput};
    use crate::app::Meta;
    use crate::app::testing::{Harness, new_id};

    const NOTE: &str = "a long enough note";

    fn dismiss(id: &str, note: &str) -> ResolveReportInput {
        ResolveReportInput {
            report_id: id.to_owned(),
            decision: ReportDecision::Dismiss,
            dismiss_reason: None,
            note: note.to_owned(),
            action: None,
        }
    }

    fn sanction(id: &str, action: Option<SanctionInput>) -> ResolveReportInput {
        ResolveReportInput {
            decision: ReportDecision::Action,
            action,
            ..dismiss(id, NOTE)
        }
    }

    #[tokio::test]
    async fn admin_resolve_report_rules() {
        let Some(h) = Harness::with_db() else { return };
        let meta = Meta::default();
        let (a, b) = (h.staffer("a@example.test"), h.staffer("b@example.test"));
        let reporter = h.user();

        // 404, closed (before the note), NOTE_REQUIRED.
        let e = h
            .cases
            .admin_resolve_report(&a, dismiss(&new_id(), NOTE), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);
        let t = h.user();
        let done = h.report(&reporter, &t, "DISMISSED", 9);
        let e = h
            .cases
            .admin_resolve_report(&a, dismiss(&done.id, "x"), &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "ALREADY_RESOLVED"));
        let open = h.report(&reporter, &t, "OPEN", 8);
        let e = h
            .cases
            .admin_resolve_report(&a, dismiss(&open.id, "short"), &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOTE_REQUIRED"));

        // Another moderator's claim blocks; the holder is free to decide. An ACTION needs its action.
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &open.id)
            .await
            .unwrap();
        let e = h
            .cases
            .admin_resolve_report(&b, dismiss(&open.id, NOTE), &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "CLAIMED"));
        let e = h
            .cases
            .admin_resolve_report(&a, sanction(&open.id, None), &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "ACTION_REQUIRED"));
        assert_eq!(h.audit_of("report.resolve").len(), 0);

        // Dismissing the only open report lifts the auto-hide and drops the claim.
        let hidden = h.member("HIDDEN");
        h.flag(&hidden, "AUTO_HIDDEN", "NORMAL", 5);
        let only = h.report(&reporter, &hidden, "OPEN", 7);
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &only.id)
            .await
            .unwrap();
        let mut input = dismiss(&only.id, NOTE);
        input.dismiss_reason = Some("NOT_A_VIOLATION".into());
        let item = h
            .cases
            .admin_resolve_report(&a, input, &meta)
            .await
            .unwrap();
        assert_eq!(
            (item.status.as_str(), item.resolution.as_deref()),
            ("DISMISSED", Some("NOT_A_VIOLATION"))
        );
        assert_eq!(item.resolved_by.as_deref(), Some(a.as_str()));
        assert_eq!(h.status_of(&hidden), "ACTIVE");
        assert_eq!(h.claim_rows(&only.id).await, 0);
        let rows = h.audit_of("report.resolve");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].entity_id.as_deref(), Some(only.id.as_str()));
        let after = rows[0].after_state.as_ref().unwrap();
        assert_eq!(
            (after["status"].as_str(), after["note"].as_str()),
            (Some("DISMISSED"), Some(NOTE))
        );

        // With another report open the target stays hidden until the last one closes; no reason
        // means NO_ACTION.
        let hidden = h.member("HIDDEN");
        let (r1, r2) = (
            h.report(&reporter, &hidden, "OPEN", 6),
            h.report(&reporter, &hidden, "IN_REVIEW", 5),
        );
        let item = h
            .cases
            .admin_resolve_report(&a, dismiss(&r1.id, NOTE), &meta)
            .await
            .unwrap();
        assert_eq!(item.resolution.as_deref(), Some("NO_ACTION"));
        assert_eq!(h.status_of(&hidden), "HIDDEN");
        h.cases
            .admin_resolve_report(&a, dismiss(&r2.id, NOTE), &meta)
            .await
            .unwrap();
        assert_eq!(h.status_of(&hidden), "ACTIVE");

        // A sanction closes every open report on the target and drops their claims.
        let target = h.user();
        let (r1, r2, r3) = (
            h.report(&reporter, &target, "OPEN", 4),
            h.report(&h.user(), &target, "OPEN", 3),
            h.report(&h.user(), &target, "DISMISSED", 2),
        );
        h.cases
            .admin_claim_queue_item(&a, "REPORT", &r1.id)
            .await
            .unwrap();
        h.cases
            .admin_claim_queue_item(&b, "REPORT", &r2.id)
            .await
            .unwrap();
        let sanction_in = SanctionInput {
            kind: T::Suspend,
            reason: "SPAM".into(),
            days: Some(3),
        };
        let item = h
            .cases
            .admin_resolve_report(&a, sanction(&r1.id, Some(sanction_in)), &meta)
            .await
            .unwrap();
        assert_eq!(
            (item.status.as_str(), item.resolution.as_deref()),
            ("ACTIONED", Some("SUSPEND"))
        );
        assert_eq!(h.status_of(&target), "SUSPENDED");
        let rows = h.reports.rows.lock().unwrap().clone();
        let status = |id: &str| rows.iter().find(|r| r.id == id).unwrap().status.clone();
        assert_eq!(
            (status(&r1.id), status(&r2.id), status(&r3.id)),
            ("ACTIONED".into(), "ACTIONED".into(), "DISMISSED".into())
        );
        assert_eq!(h.claim_rows(&r1.id).await + h.claim_rows(&r2.id).await, 0);
        let actions = h.cases.admin_moderation_actions(&target).await.unwrap();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].report_id.as_deref(), Some(r1.id.as_str()));
        assert_eq!(actions[0].actor_id.as_deref(), Some(a.as_str()));
        let resolved = h.audit_of("report.resolve");
        let last = resolved.last().unwrap().after_state.as_ref().unwrap();
        assert_eq!(last["status"], "ACTIONED");
        assert_eq!(last["closedReportIds"].as_array().unwrap().len(), 2);
        assert_eq!(h.audit_of("user.suspend").len(), 1);
        let e = h
            .cases
            .admin_resolve_report(&a, dismiss(&r2.id, NOTE), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "ALREADY_RESOLVED");
    }
}
