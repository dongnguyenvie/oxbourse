//! `adminRemoveBanEntry` (MOD-22): unlists a value.

use oxb_kernel_core::{AppError, codes, ids};
use serde_json::json;

use super::audit::{ENTITY_BAN_ENTRY, Entry};
use super::{Meta, UseCases};
use crate::domain::ban;
use crate::domain::note_ok;

impl UseCases {
    /// Deletes the entry; 404 when it does not exist.
    pub async fn admin_remove_ban_entry(
        &self,
        actor_id: &str,
        id: &str,
        note: &str,
        meta: &Meta,
    ) -> Result<(), AppError> {
        if !note_ok(note) {
            return Err(AppError::bad_request(codes::NOTE_REQUIRED, ""));
        }
        if !ids::valid(id) {
            return Err(AppError::not_found("ban entry"));
        }
        let entry = self
            .repo
            .ban_entry_by_id(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::not_found("ban entry"))?;
        let mut tx = self.db.begin().await?;
        let done = async {
            self.repo.delete_ban_entry(tx.conn(), id).await?;
            self.record(
                &mut tx,
                meta,
                Entry {
                    actor_id: Some(actor_id),
                    action: "ban_list.remove",
                    entity: ENTITY_BAN_ENTRY,
                    entity_id: id.to_owned(),
                    target_user_id: None,
                    before: Some(json!({
                        "kind": entry.kind,
                        "hashPrefix": ban::prefix(&entry.value_hash),
                        "reason": entry.reason,
                        "userId": entry.user_id,
                        "actionId": entry.action_id,
                    })),
                    after: Some(json!({ "note": note.trim() })),
                },
            )
            .await
        }
        .await;
        match done {
            Ok(()) => Ok(tx.commit().await?),
            Err(e) => {
                let _ = tx.rollback().await;
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};
    use crate::app::{AddBanEntryInput, Meta};

    #[tokio::test]
    async fn admin_remove_ban_entry_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = h.staffer("staff@example.test");
        let meta = Meta::default();
        let added = h
            .cases
            .admin_add_ban_entry(
                &staff,
                AddBanEntryInput {
                    kind: "EMAIL".into(),
                    value: format!("rm.{}@example.test", new_id()),
                    reason: "SPAM".into(),
                    note: "a long enough note".into(),
                },
                &meta,
            )
            .await
            .unwrap();
        let id = added.entry.id.clone();
        let e = h
            .cases
            .admin_remove_ban_entry(&staff, &id, "short", &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOTE_REQUIRED"));
        for bad in ["not-an-id".to_owned(), new_id()] {
            let e = h
                .cases
                .admin_remove_ban_entry(&staff, &bad, "a long enough note", &meta)
                .await
                .unwrap_err();
            assert_eq!(e.status(), 404, "{bad}");
        }
        assert!(h.audit_of("ban_list.remove").is_empty());
        h.cases
            .admin_remove_ban_entry(&staff, &id, "a long enough note", &meta)
            .await
            .unwrap();
        let rows = h.audit_of("ban_list.remove");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].entity_id.as_deref(), Some(id.as_str()));
        let e = h
            .cases
            .admin_remove_ban_entry(&staff, &id, "a long enough note", &meta)
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);
        // Listing the value again makes a new entry: the first one is gone.
        let again = h
            .cases
            .admin_add_ban_entry(
                &staff,
                AddBanEntryInput {
                    kind: "EMAIL".into(),
                    value: "other-value@example.test".into(),
                    reason: "SPAM".into(),
                    note: "a long enough note".into(),
                },
                &meta,
            )
            .await
            .unwrap();
        assert_ne!(again.entry.id, id);
    }
}
