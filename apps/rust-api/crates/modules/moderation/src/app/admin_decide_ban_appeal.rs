//! `adminDecideBanAppeal` (MOD-85..88): upholds or overturns an appeal. The caller has checked
//! `report:resolve` (and `user:restore` for an overturn).

use oxb_infra_mailer::Data;
use oxb_kernel_core::enums::ModerationActionType;
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Tx;
use serde_json::json;

use super::Meta;
use super::UseCases;
use super::act::{ActInput, AppealClose};
use super::appeal_items::AppealItem;
use super::appeal_tokens::still_applies;
use super::audit::Entry;
use crate::domain::{APPEAL_OVERTURNED_REASON, Appeal, note_ok};

const ENTITY_APPEAL: &str = "Appeal";

impl UseCases {
    /// Decides the appeal and returns it as the queue shows it. `decision` is `UPHOLD` or `OVERTURN`.
    pub async fn admin_decide_ban_appeal(
        &self,
        actor_id: &str,
        appeal_id: &str,
        overturn: bool,
        note: &str,
        meta: &Meta,
    ) -> Result<AppealItem, AppError> {
        let note = note.trim();
        if !note_ok(note) {
            return Err(AppError::bad_request(codes::NOTE_REQUIRED, ""));
        }
        if !oxb_kernel_core::ids::valid(appeal_id) {
            return Err(AppError::not_found("appeal"));
        }
        let appeal = self
            .repo
            .appeal_by_id(self.db.conn(), appeal_id)
            .await?
            .ok_or_else(|| AppError::not_found("appeal"))?;
        if appeal.status != "PENDING" {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        let status = if overturn { "OVERTURNED" } else { "UPHELD" };
        let close = AppealClose {
            appeal: appeal.clone(),
            status,
            note: note.to_owned(),
            actor_id: actor_id.to_owned(),
        };
        self.close_appeal_flow(&close, meta).await?;
        self.notify_appeal(&appeal, status).await;
        tracing::info!(appeal_id = %appeal.id, status, actor = %actor_id, "moderation: appeal decided");
        let decided = self
            .repo
            .appeal_by_id(self.db.conn(), &appeal.id)
            .await?
            .ok_or_else(|| AppError::not_found("appeal"))?;
        self.appeal_items(std::slice::from_ref(&decided))
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::not_found("appeal"))
    }

    /// Writes the decision; an overturn whose sanction still holds restores the member in the same
    /// transaction (MOD-86).
    async fn close_appeal_flow(&self, c: &AppealClose, meta: &Meta) -> Result<(), AppError> {
        let restore = c.status == "OVERTURNED" && self.needs_restore(&c.appeal).await?;
        if restore {
            self.act_closing(
                ActInput {
                    user_id: c.appeal.user_id.clone(),
                    kind: ModerationActionType::Restore,
                    reason: APPEAL_OVERTURNED_REASON.to_owned(),
                    note: c.note.clone(),
                    days: None,
                    actor_id: Some(c.actor_id.clone()),
                    report_id: None,
                },
                meta,
                Some(c),
                None,
            )
            .await?;
            return Ok(());
        }
        let mut tx = self.db.begin().await?;
        match self.close_appeal(&mut tx, c, meta).await {
            Ok(()) => {
                tx.commit().await?;
                Ok(())
            }
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }

    /// Closes the appeal and its audit row inside `tx`; `ALREADY_RESOLVED` when another
    /// moderator decided it first (the caller rolls back, the restore with it).
    pub(super) async fn close_appeal(
        &self,
        tx: &mut Tx<'_>,
        c: &AppealClose,
        meta: &Meta,
    ) -> Result<(), AppError> {
        let won = self
            .repo
            .decide_appeal(
                tx.conn(),
                &c.appeal.id,
                c.status,
                &c.note,
                &c.actor_id,
                self.clock.now(),
            )
            .await?;
        if !won {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        self.record(
            tx,
            meta,
            Entry {
                actor_id: Some(&c.actor_id),
                action: if c.status == "OVERTURNED" {
                    "appeal.overturn"
                } else {
                    "appeal.uphold"
                },
                entity: ENTITY_APPEAL,
                entity_id: c.appeal.id.clone(),
                target_user_id: Some(&c.appeal.user_id),
                before: Some(json!({ "status": "PENDING" })),
                after: Some(json!({
                    "status": c.status,
                    "note": c.note,
                    "userId": c.appeal.user_id,
                    "actionId": c.appeal.action_id,
                    "sanctionType": c.appeal.sanction_type,
                })),
            },
        )
        .await
    }

    /// A restore is due while the sanction still applies, or while the ban's list entries remain.
    async fn needs_restore(&self, a: &Appeal) -> Result<bool, AppError> {
        let states = self
            .consumers
            .accounts
            .states(std::slice::from_ref(&a.user_id))
            .await?;
        if still_applies(states.get(&a.user_id), self.clock.now(), &a.sanction_type) {
            return Ok(true);
        }
        if a.sanction_type != "BAN" {
            return Ok(false);
        }
        let n = self
            .repo
            .count_ban_entries_of_actions(self.db.conn(), std::slice::from_ref(&a.action_id))
            .await?;
        Ok(n.get(&a.action_id).copied().unwrap_or(0) > 0)
    }

    /// Mails the outcome (MOD-88): generic text, never the note; a member without a real address
    /// sees it on the next sign-in. A failed mail never fails the decision.
    async fn notify_appeal(&self, a: &Appeal, status: &str) {
        let Ok(states) = self
            .consumers
            .accounts
            .states(std::slice::from_ref(&a.user_id))
            .await
        else {
            return;
        };
        let Some(st) = states.get(&a.user_id) else {
            return;
        };
        if !st.email.contains('@') || st.email.ends_with(".invalid") {
            return;
        }
        let mut locale = if a.locale.is_empty() {
            st.locale.clone()
        } else {
            a.locale.clone()
        };
        let base = self.web_url.trim_end_matches('/');
        let prefix = if locale == "vi" {
            "/vi"
        } else {
            locale = "en".to_owned();
            ""
        };
        let (outcome, link) = if status == "OVERTURNED" {
            ("overturned", format!("{base}/sign-in"))
        } else {
            ("upheld", format!("{base}{prefix}/community-guidelines"))
        };
        let sanction = if a.sanction_type == "BAN" {
            "ban"
        } else {
            "suspension"
        };
        let mut data = Data::new();
        data.insert("outcome".into(), outcome.into());
        data.insert("sanction".into(), sanction.into());
        data.insert("linkUrl".into(), link.into());
        data.insert("locale".into(), locale.into());
        if let Err(e) = self.mail.send("appeal-decided", &st.email, &data).await {
            tracing::warn!(appeal_id = %a.id, error = %e, "moderation: appeal mail failed");
        }
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::Meta;
    use crate::app::testing::{Harness, new_id};

    const NOTE: &str = "a long enough note";

    #[tokio::test]
    async fn admin_decide_ban_appeal_rules() {
        let Some(h) = Harness::with_db() else { return };
        let meta = Meta::default();
        let staff = h.staffer("staff@example.test");
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let id = h.appeal(&ban).await;

        let e = h
            .cases
            .admin_decide_ban_appeal(&staff, &id, false, "short", &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOTE_REQUIRED"));
        for bad in ["nope".to_owned(), new_id()] {
            let e = h
                .cases
                .admin_decide_ban_appeal(&staff, &bad, true, NOTE, &meta)
                .await
                .unwrap_err();
            assert_eq!(e.status(), 404, "{bad}");
        }

        // Upheld: the ban stays, the appeal closes, a second decision is refused.
        let item = h
            .cases
            .admin_decide_ban_appeal(&staff, &id, false, NOTE, &meta)
            .await
            .unwrap();
        assert_eq!(
            (item.status.as_str(), item.note.as_deref()),
            ("UPHELD", Some(NOTE))
        );
        assert_eq!(item.decided_by.as_deref(), Some(staff.as_str()));
        assert_eq!(h.status_of(&user), "BANNED");
        assert_eq!(h.audit_of("appeal.uphold").len(), 1);
        for overturn in [false, true] {
            let e = h
                .cases
                .admin_decide_ban_appeal(&staff, &id, overturn, NOTE, &meta)
                .await
                .unwrap_err();
            assert_eq!((e.status(), e.code()), (409, "ALREADY_RESOLVED"));
        }
        assert_eq!(h.status_of(&user), "BANNED");

        // Overturned: restore, ban entries and appeal move together.
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let id = h.appeal(&ban).await;
        h.clock.advance(chrono::Duration::seconds(5));
        let item = h
            .cases
            .admin_decide_ban_appeal(&staff, &id, true, NOTE, &meta)
            .await
            .unwrap();
        assert_eq!(item.status, "OVERTURNED");
        assert_eq!(item.action.ban_entries, 0);
        assert_eq!(h.status_of(&user), "ACTIVE");
        let kinds: Vec<_> = h
            .cases
            .admin_moderation_actions(&user)
            .await
            .unwrap()
            .into_iter()
            .map(|a| (a.r#type, a.reason))
            .collect();
        assert_eq!(
            kinds[0],
            ("RESTORE".to_owned(), "appeal_overturned".to_owned())
        );
        assert_eq!(kinds.len(), 2);
        assert_eq!(h.audit_of("appeal.overturn").len(), 1);
        assert!(
            h.audit_of("user.restore")
                .iter()
                .any(|e| e.entity_id.as_deref() == Some(user.as_str()))
        );

        // Two moderators overturning together: one wins, the other rolls back whole.
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let id = h.appeal(&ban).await;
        let (a, b) = tokio::join!(
            h.cases
                .admin_decide_ban_appeal(&staff, &id, true, NOTE, &meta),
            h.cases
                .admin_decide_ban_appeal(&staff, &id, true, NOTE, &meta),
        );
        let (ok, err): (Vec<_>, Vec<_>) = [a, b].into_iter().partition(|r| r.is_ok());
        assert_eq!((ok.len(), err.len()), (1, 1));
        assert_eq!(err[0].as_ref().unwrap_err().code(), "ALREADY_RESOLVED");
        let restores = h
            .cases
            .admin_moderation_actions(&user)
            .await
            .unwrap()
            .iter()
            .filter(|a| a.r#type == "RESTORE")
            .count();
        assert_eq!(restores, 1);
        assert_eq!(h.status_of(&user), "ACTIVE");
    }
}
