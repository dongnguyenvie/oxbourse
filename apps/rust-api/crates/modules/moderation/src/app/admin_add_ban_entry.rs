//! `adminAddBanEntry` (MOD-22): lists an identity value by hand.

use oxb_kernel_core::{AppError, codes, ids};
use oxb_kernel_db::Tx;
use serde_json::json;

use super::audit::{ENTITY_BAN_ENTRY, Entry};
use super::{BanEntryView, Meta, UseCases};
use crate::domain::ban;
use crate::domain::{BanEntry, note_ok};

/// What an added entry carries.
#[derive(Debug, Clone)]
pub struct AddBanEntryInput {
    pub kind: String,
    pub value: String,
    pub reason: String,
    pub note: String,
}

impl UseCases {
    /// Lists the value; a value already listed answers its existing entry.
    pub async fn admin_add_ban_entry(
        &self,
        actor_id: &str,
        input: AddBanEntryInput,
        meta: &Meta,
    ) -> Result<BanEntryView, AppError> {
        if !note_ok(&input.note) {
            return Err(AppError::bad_request(codes::NOTE_REQUIRED, ""));
        }
        if input.reason.trim().is_empty() {
            return Err(AppError::bad_request(codes::REASON_REQUIRED, ""));
        }
        let value = ban::normalise(&input.kind, &input.value);
        let hash = ban::hash(&self.ban_secret, &value);
        let entry = match self.repo.ban_entry_by_hash(self.db.conn(), &hash).await? {
            Some(existing) => existing,
            None => self.insert_entry(actor_id, &input, hash, meta).await?,
        };
        let mut views = self.ban_views(vec![entry]).await?;
        views.pop().ok_or_else(|| AppError::internal("ban entry"))
    }

    async fn insert_entry(
        &self,
        actor_id: &str,
        input: &AddBanEntryInput,
        hash: String,
        meta: &Meta,
    ) -> Result<BanEntry, AppError> {
        let entry = BanEntry {
            id: ids::new_string(),
            kind: input.kind.clone(),
            value_hash: hash,
            reason: input.reason.trim().to_owned(),
            note: Some(input.note.trim().to_owned()),
            user_id: None,
            action_id: None,
            actor_id: Some(actor_id.to_owned()),
            created_at: self.clock.now(),
        };
        let mut tx = self.db.begin().await?;
        match self.write_entry(&mut tx, &entry, meta).await {
            Ok(()) => tx.commit().await?,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e);
            }
        }
        Ok(entry)
    }

    async fn write_entry(
        &self,
        tx: &mut Tx<'_>,
        entry: &BanEntry,
        meta: &Meta,
    ) -> Result<(), AppError> {
        self.repo
            .insert_ban_entries(tx.conn(), std::slice::from_ref(entry))
            .await?;
        self.record(
            tx,
            meta,
            Entry {
                actor_id: entry.actor_id.as_deref(),
                action: "ban_list.add",
                entity: ENTITY_BAN_ENTRY,
                entity_id: entry.id.clone(),
                target_user_id: None,
                before: None,
                after: Some(json!({
                    "kind": entry.kind,
                    "hashPrefix": ban::prefix(&entry.value_hash),
                    "reason": entry.reason,
                    "note": entry.note,
                })),
            },
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, SECRET, new_id};

    fn input(value: &str) -> AddBanEntryInput {
        AddBanEntryInput {
            kind: "EMAIL".into(),
            value: value.into(),
            reason: "SPAM".into(),
            note: "a long enough note".into(),
        }
    }

    #[tokio::test]
    async fn admin_add_ban_entry_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = h.staffer("staff@example.test");
        let meta = Meta::default();
        let mut short = input("x@example.test");
        short.note = "short".into();
        let e = h
            .cases
            .admin_add_ban_entry(&staff, short, &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOTE_REQUIRED"));
        let mut blank = input("x@example.test");
        blank.reason = " ".into();
        let e = h
            .cases
            .admin_add_ban_entry(&staff, blank, &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "REASON_REQUIRED");

        // The address is listed in its canonical form, as a keyed hash.
        let tag = new_id();
        let raw = format!("  Some Name <Ban.{tag}@Example.TEST> ");
        let view = h
            .cases
            .admin_add_ban_entry(&staff, input(&raw), &meta)
            .await
            .unwrap();
        let hash = ban::hash(SECRET, &format!("ban.{tag}@example.test"));
        assert_eq!(view.entry.value_hash, hash);
        assert_eq!(view.hash_prefix, ban::prefix(&hash));
        assert_eq!(view.actor_email.as_deref(), Some("staff@example.test"));
        assert_eq!(view.entry.actor_id.as_deref(), Some(staff.as_str()));
        assert_eq!(h.audit_of("ban_list.add").len(), 1);

        // Another spelling of the same address answers the entry, with no second row or audit.
        let again = h
            .cases
            .admin_add_ban_entry(&staff, input(&format!("ban.{tag}@example.test")), &meta)
            .await
            .unwrap();
        assert_eq!(again.entry.id, view.entry.id);
        assert_eq!(h.audit_of("ban_list.add").len(), 1);
    }
}
