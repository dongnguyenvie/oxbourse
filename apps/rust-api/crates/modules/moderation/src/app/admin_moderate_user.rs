//! `adminModerateUser` (MOD-16..22): the decision of [`UseCases::act`] on a member.

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::ModerationActionType;

use super::{ActInput, Meta, UseCases};
use crate::domain::Action;

/// What a staff decision on a member carries.
#[derive(Debug, Clone)]
pub struct ModerateUserInput {
    pub kind: ModerationActionType,
    pub reason: String,
    pub note: String,
    pub days: Option<i64>,
}

impl UseCases {
    /// Takes the decision as staff account `actor_id`.
    pub async fn admin_moderate_user(
        &self,
        actor_id: &str,
        user_id: &str,
        input: ModerateUserInput,
        meta: &Meta,
    ) -> Result<Action, AppError> {
        self.act(
            ActInput {
                user_id: user_id.to_owned(),
                kind: input.kind,
                reason: input.reason,
                note: input.note,
                days: input.days,
                actor_id: Some(actor_id.to_owned()),
                report_id: None,
            },
            meta,
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use super::*;
    use crate::app::testing::{Harness, new_id};

    fn input(kind: T, note: &str, days: Option<i64>) -> ModerateUserInput {
        ModerateUserInput {
            kind,
            reason: "SPAM".into(),
            note: note.into(),
            days,
        }
    }

    #[tokio::test]
    async fn admin_moderate_user_rules() {
        let Some(h) = Harness::with_db() else { return };
        let admin = new_id();
        let meta = Meta::default();
        let u = h.user();
        let run = |u: &str, i: ModerateUserInput| {
            let (cases, admin, u, meta) =
                (h.cases.clone(), admin.clone(), u.to_owned(), meta.clone());
            async move { cases.admin_moderate_user(&admin, &u, i, &meta).await }
        };

        // Validation: note, reason, duration, target.
        let e = run(&u, input(T::Warn, "short", None)).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOTE_REQUIRED"));
        let mut no_reason = input(T::Warn, "a long enough note", None);
        no_reason.reason = "  ".into();
        assert_eq!(
            run(&u, no_reason).await.unwrap_err().code(),
            "REASON_REQUIRED"
        );
        for days in [None, Some(0), Some(91)] {
            let e = run(&u, input(T::Suspend, "a long enough note", days))
                .await
                .unwrap_err();
            assert_eq!(e.code(), "INVALID_DURATION", "{days:?}");
        }
        let e = run(&new_id(), input(T::Warn, "a long enough note", None))
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);

        // WARN leaves the status, SUSPEND sets it with the end, BAN lists the identities.
        let warn = run(&u, input(T::Warn, "a long enough note", None))
            .await
            .unwrap();
        assert_eq!(warn.actor_id.as_deref(), Some(admin.as_str()));
        assert_eq!(h.status_of(&u), "ACTIVE");
        let sus = run(&u, input(T::Suspend, "a long enough note", Some(7)))
            .await
            .unwrap();
        assert_eq!(h.status_of(&u), "SUSPENDED");
        assert_eq!(
            sus.expires_at,
            Some(h.clock.now() + chrono::Duration::days(7))
        );
        h.set_state(&u, "ACTIVE", None);
        run(&u, input(T::Ban, "a long enough note", None))
            .await
            .unwrap();
        assert_eq!(h.status_of(&u), "BANNED");
        let e = run(&u, input(T::Suspend, "a long enough note", Some(7)))
            .await
            .unwrap_err();
        assert_eq!(e.code(), "INVALID_TARGET");
        // The table is shared with parallel tests: walk the pages until the entry shows.
        let mut after = None;
        let mut listed = false;
        loop {
            let page = h
                .cases
                .admin_ban_entries(oxb_kernel_core::PageInput { first: 100, after })
                .await
                .unwrap();
            listed |= page
                .data
                .iter()
                .any(|v| v.entry.user_id.as_deref() == Some(u.as_str()));
            if listed || !page.page_info.has_next_page {
                break;
            }
            after = page.page_info.end_cursor;
        }
        assert!(listed);

        // RESTORE reactivates and removes the ban entries.
        run(&u, input(T::Restore, "a long enough note", None))
            .await
            .unwrap();
        assert_eq!(h.status_of(&u), "ACTIVE");
        let entries = h
            .cases
            .admin_ban_entries(oxb_kernel_core::PageInput {
                first: 100,
                after: None,
            })
            .await
            .unwrap();
        assert!(
            !entries
                .data
                .iter()
                .any(|v| v.entry.user_id.as_deref() == Some(u.as_str()))
        );
        assert_eq!(h.audit_of("user.ban").len(), 1);
        assert_eq!(h.audit_of("user.restore").len(), 1);
    }
}
