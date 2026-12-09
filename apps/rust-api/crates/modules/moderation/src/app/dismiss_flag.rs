//! `adminDismissFlag` (MOD-39, SAF-22): closes one open flag; dismissing AUTO_HIDDEN also lifts the
//! hide.

use oxb_kernel_core::{AppError, codes};
use serde_json::json;

use super::audit::Entry;
use super::reports::{AUDIT_FLAG_DISMISS, ENTITY_USER_FLAG};
use super::{FlagItem, Meta, UseCases};

impl UseCases {
    /// Dismisses the flag and returns it as the queue shows it.
    pub async fn admin_dismiss_flag(
        &self,
        actor_id: &str,
        id: &str,
        meta: &Meta,
    ) -> Result<FlagItem, AppError> {
        let flags = &self.consumers.flags;
        let f = flags
            .flag(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        if f.resolved_at.is_some() {
            return Err(AppError::conflict(codes::ALREADY_RESOLVED, ""));
        }
        if f.r#type == "AUTO_HIDDEN" {
            self.lift_auto_hide(&f.user_id, "DISMISS").await;
        } else {
            flags
                .resolve_flag_by_id(self.db.conn(), &f.id, "DISMISS", self.clock.now())
                .await?;
        }
        let details = f.details.as_ref().map(|d| d.to_string());
        self.record_quietly(
            meta,
            Entry {
                actor_id: Some(actor_id),
                action: AUDIT_FLAG_DISMISS,
                entity: ENTITY_USER_FLAG,
                entity_id: f.id.clone(),
                target_user_id: Some(&f.user_id),
                before: Some(json!({ "type": f.r#type, "details": details })),
                after: Some(json!({ "resolution": "DISMISS" })),
            },
        )
        .await;
        let updated = flags
            .flag(self.db.conn(), id)
            .await?
            .ok_or_else(|| AppError::not_found(""))?;
        Ok(self.flag_items(&[updated]).await?.remove(0))
    }
}

#[cfg(test)]
mod tests {
    use crate::app::Meta;
    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn admin_dismiss_flag_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = new_id();
        let meta = Meta::default();
        let u = h.user();
        // A flag of another type just closes.
        let f = h.flag(&u, "LOW_TRUST", "NORMAL", 5);
        let item = h
            .cases
            .admin_dismiss_flag(&staff, &f.id, &meta)
            .await
            .unwrap();
        assert_eq!(item.resolution.as_deref(), Some("DISMISS"));
        assert!(item.resolved_at.is_some());
        assert_eq!(h.status_of(&u), "ACTIVE");
        let rows = h.audit_of("flag.dismiss");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].entity_id.as_deref(), Some(f.id.as_str()));
        // A second dismissal and an unknown flag.
        let e = h
            .cases
            .admin_dismiss_flag(&staff, &f.id, &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "ALREADY_RESOLVED"));
        let e = h
            .cases
            .admin_dismiss_flag(&staff, &new_id(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);
        // AUTO_HIDDEN lifts the hide.
        let hidden = h.member("HIDDEN");
        let af = h.flag(&hidden, "AUTO_HIDDEN", "NORMAL", 5);
        let item = h
            .cases
            .admin_dismiss_flag(&staff, &af.id, &meta)
            .await
            .unwrap();
        assert_eq!(item.resolution.as_deref(), Some("DISMISS"));
        assert_eq!(h.status_of(&hidden), "ACTIVE");
        assert_eq!(h.audit_of("flag.dismiss").len(), 2);
    }
}
