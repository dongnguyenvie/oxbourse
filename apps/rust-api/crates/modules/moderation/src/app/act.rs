//! `Act`: a moderator's decision on a member (MOD-16..22). The action, the status change, the ban
//! entries, the audit row and `moderation.actionTaken` commit together.

use chrono::{DateTime, Duration, Utc};
use oxb_infra_queue::{EnqueueOptions, QueueExt};
use oxb_kernel_core::enums::{MemberStatus, ModerationActionType};
use oxb_kernel_core::{AppError, codes, ids};
use oxb_kernel_db::Tx;
use oxb_mod_moderation_port::ActionTaken;
use serde_json::json;

use super::UseCases;
use super::audit::{ENTITY_USER, Entry};
use crate::domain::ban;
use crate::domain::jobs::{END_SUSPENSION, EndSuspensionPayload};
use crate::domain::{Action, BanEntry, MemberState, SUSPEND_DAYS_MAX, Transition, note_ok, until};

/// Where a staff request came from, for the audit row.
#[derive(Debug, Clone, Default)]
pub struct Meta {
    pub request_id: Option<String>,
    pub ip: Option<String>,
    pub user_agent: Option<String>,
}

/// What a decision carries.
#[derive(Debug, Clone)]
pub struct ActInput {
    pub user_id: String,
    pub kind: ModerationActionType,
    pub reason: String,
    pub note: String,
    pub days: Option<i64>,
    pub actor_id: Option<String>,
    pub report_id: Option<String>,
}

/// An appeal an overturn closes in the same transaction as its restore (MOD-86).
pub(super) struct AppealClose {
    pub appeal: crate::domain::Appeal,
    pub status: &'static str,
    pub note: String,
    pub actor_id: String,
}

/// The report a sanction resolves: every open report on its target closes with the action, and
/// their claims drop, in the decision's transaction (MOD-17, MOD-31).
pub(super) struct ReportClose {
    pub report_id: String,
    pub reported_id: String,
    pub actor_id: String,
}

struct Applied {
    action: Action,
    before: MemberState,
    after: Transition,
    ban_added: u64,
    ban_removed: u64,
}

fn audit_action(t: ModerationActionType) -> &'static str {
    match t {
        ModerationActionType::Warn => "user.warn",
        ModerationActionType::Suspend => "user.suspend",
        ModerationActionType::Ban => "user.ban",
        ModerationActionType::Restore => "user.restore",
    }
}

impl UseCases {
    /// Takes the decision and returns the action.
    pub async fn act(&self, input: ActInput, meta: &Meta) -> Result<Action, AppError> {
        Ok(self.act_closing(input, meta, None, None).await?.0)
    }

    /// [`Self::act`] that also closes `close` inside the decision's transaction.
    pub(super) async fn act_closing(
        &self,
        input: ActInput,
        meta: &Meta,
        close: Option<&AppealClose>,
        report: Option<&ReportClose>,
    ) -> Result<(Action, Vec<String>), AppError> {
        let now = self.clock.now();
        let action = self.build_action(&input, now)?;
        let before = self
            .consumers
            .accounts
            .state(self.db.conn(), &input.user_id)
            .await?
            .ok_or_else(|| AppError::not_found("member"))?;
        if action.r#type == ModerationActionType::Suspend.as_str()
            && before.status == MemberStatus::Banned.as_str()
        {
            return Err(AppError::bad_request(codes::INVALID_TARGET, ""));
        }
        let mut tx = self.db.begin().await?;
        let applied = match self.apply(&mut tx, action, before, now).await {
            Ok(a) => a,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e);
            }
        };
        if let Err(e) = self.record_act(&mut tx, meta, &input, &applied).await {
            let _ = tx.rollback().await;
            return Err(e);
        }
        let mut closed = Vec::new();
        if let Some(r) = report {
            match self.close_report_set(&mut tx, r, &applied.action).await {
                Ok(ids) => closed = ids,
                Err(e) => {
                    let _ = tx.rollback().await;
                    return Err(e);
                }
            }
        }
        if let Some(c) = close
            && let Err(e) = self.close_appeal(&mut tx, c, meta).await
        {
            let _ = tx.rollback().await;
            return Err(e);
        }
        tx.commit().await?;
        self.after_commit(&applied.action).await;
        Ok((applied.action, closed))
    }

    fn build_action(&self, i: &ActInput, now: DateTime<Utc>) -> Result<Action, AppError> {
        if !note_ok(&i.note) {
            return Err(AppError::bad_request(codes::NOTE_REQUIRED, ""));
        }
        if i.reason.trim().is_empty() {
            return Err(AppError::bad_request(codes::REASON_REQUIRED, ""));
        }
        let mut expires_at = None;
        if i.kind == ModerationActionType::Suspend {
            match i.days {
                Some(d) if (1..=SUSPEND_DAYS_MAX).contains(&d) => {
                    expires_at = Some(now + Duration::days(d));
                }
                _ => return Err(AppError::bad_request(codes::INVALID_DURATION, "")),
            }
        }
        Ok(Action {
            id: ids::new_string(),
            user_id: i.user_id.clone(),
            r#type: i.kind.as_str().to_owned(),
            reason: i.reason.trim().to_owned(),
            note: i.note.trim().to_owned(),
            expires_at,
            actor_id: i.actor_id.clone(),
            report_id: i.report_id.clone(),
            acknowledged_at: None,
            created_at: now,
        })
    }

    /// The writes of one decision, inside `tx`.
    async fn apply(
        &self,
        tx: &mut Tx<'_>,
        action: Action,
        before: MemberState,
        now: DateTime<Utc>,
    ) -> Result<Applied, AppError> {
        self.repo.create_action(tx.conn(), &action).await?;
        let (mut added, mut removed) = (0, 0);
        let to = match action.r#type.as_str() {
            "SUSPEND" => Some(Transition {
                status: MemberStatus::Suspended.as_str().to_owned(),
                suspended_until: action.expires_at,
            }),
            "BAN" => {
                added = self.ban_identities(tx, &action, now).await?;
                Some(Transition {
                    status: MemberStatus::Banned.as_str().to_owned(),
                    suspended_until: None,
                })
            }
            "RESTORE" => {
                removed = self
                    .repo
                    .delete_ban_entries_of_bans(tx.conn(), &action.user_id)
                    .await?;
                let sanctioned = [
                    MemberStatus::Suspended,
                    MemberStatus::Banned,
                    MemberStatus::Hidden,
                ]
                .iter()
                .any(|s| s.as_str() == before.status);
                sanctioned.then(|| Transition {
                    status: if before.onboarding_completed {
                        MemberStatus::Active
                    } else {
                        MemberStatus::Onboarding
                    }
                    .as_str()
                    .to_owned(),
                    suspended_until: None,
                })
            }
            _ => (before.status == MemberStatus::Hidden.as_str()).then(|| Transition {
                status: MemberStatus::Active.as_str().to_owned(),
                suspended_until: before.suspended_until,
            }),
        };
        if let Some(t) = &to {
            self.consumers
                .accounts
                .set_status(tx, &action.user_id, t)
                .await?;
        }
        let event = ActionTaken {
            action_id: action.id.clone(),
            user_id: action.user_id.clone(),
            r#type: action.r#type.clone(),
            reason: action.reason.clone(),
            expires_at: action.expires_at,
        };
        self.publish_action_taken(tx, &event).await?;
        Ok(Applied {
            after: to.unwrap_or(Transition {
                status: before.status.clone(),
                suspended_until: before.suspended_until,
            }),
            action,
            before,
            ban_added: added,
            ban_removed: removed,
        })
    }

    /// Lists the member's identity values on the ban list (MOD-22).
    async fn ban_identities(
        &self,
        tx: &mut Tx<'_>,
        a: &Action,
        now: DateTime<Utc>,
    ) -> Result<u64, AppError> {
        let values = self.consumers.accounts.identity_values(&a.user_id).await?;
        let rows: Vec<BanEntry> = values
            .iter()
            .map(|v| BanEntry {
                id: ids::new_string(),
                kind: v.kind.clone(),
                value_hash: ban::hash(&self.ban_secret, &ban::normalise(&v.kind, &v.value)),
                reason: a.reason.clone(),
                note: Some(a.note.clone()),
                user_id: Some(a.user_id.clone()),
                action_id: Some(a.id.clone()),
                actor_id: a.actor_id.clone(),
                created_at: now,
            })
            .collect();
        Ok(self.repo.insert_ban_entries(tx.conn(), &rows).await?)
    }

    async fn record_act(
        &self,
        tx: &mut Tx<'_>,
        meta: &Meta,
        input: &ActInput,
        applied: &Applied,
    ) -> Result<(), AppError> {
        let a = &applied.action;
        let before = json!({
            "status": applied.before.status,
            "suspendedUntil": applied.before.suspended_until,
        });
        let after = json!({
            "state": {
                "status": applied.after.status,
                "suspendedUntil": applied.after.suspended_until,
            },
            "actionId": a.id,
            "reason": a.reason,
            "note": a.note,
            "reportId": a.report_id,
            "banEntries": { "added": applied.ban_added, "removed": applied.ban_removed },
        });
        self.record(
            tx,
            meta,
            Entry {
                actor_id: input.actor_id.as_deref(),
                action: audit_action(input.kind),
                entity: ENTITY_USER,
                entity_id: a.user_id.clone(),
                target_user_id: Some(&a.user_id),
                before: Some(before),
                after: Some(after),
            },
        )
        .await
    }

    /// Flag resolution, session revocation and the end of a suspension: each step best effort.
    async fn after_commit(&self, a: &Action) {
        let resolution = a.r#type.to_lowercase();
        if let Err(e) = self
            .consumers
            .flags
            .resolve_flag(&a.user_id, "AUTO_HIDDEN", &resolution)
            .await
        {
            tracing::error!(user_id = %a.user_id, error = %e, "moderation: resolving the flag failed");
        }
        let ends = a.r#type == ModerationActionType::Suspend.as_str();
        if (ends || a.r#type == ModerationActionType::Ban.as_str())
            && let Err(e) = self.consumers.accounts.revoke_sessions(&a.user_id).await
        {
            tracing::error!(user_id = %a.user_id, error = %e, "moderation: revoking sessions failed");
        }
        if let (true, Some(at)) = (ends, a.expires_at) {
            let delay = until(self.clock.now(), at);
            let payload = EndSuspensionPayload {
                user_id: a.user_id.clone(),
                action_id: a.id.clone(),
            };
            let opts = EnqueueOptions::new()
                .delay(delay)
                .dedupe_id(format!("suspension-end:{}", a.id));
            if let Err(e) = self.jobs.enqueue_json(END_SUSPENSION, &payload, opts).await {
                tracing::error!(action_id = %a.id, error = %e, "moderation: scheduling the suspension end failed");
            }
        }
    }
}
