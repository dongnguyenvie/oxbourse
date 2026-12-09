//! The shared step of the link use cases: one identity per provider (ACC-20); already linked
//! to this member is returned as is; linked to another member, or the member has another of the
//! provider: `IDENTITY_IN_USE`; on the ban list: `ACCOUNT_BANNED` (ACC-72).

use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::AuthProvider;
use oxb_kernel_core::ids;
use oxb_mod_auth_port::{BanListQuery, UserIdentity, VerifiedIdentity};

use super::{MemberIdentity, UseCases};
use crate::domain::{account_banned, canonical_email, not_found, provider_subject};

impl UseCases {
    /// Links a Google identity (ACC-21).
    pub async fn link_google_identity(
        &self,
        user_id: &str,
        id_token: &str,
    ) -> Result<MemberIdentity, AppError> {
        let v = self.consumers.accounts.verify_google(id_token).await?;
        self.link(user_id, AuthProvider::Google, &v).await
    }

    async fn link(
        &self,
        user_id: &str,
        provider: AuthProvider,
        v: &VerifiedIdentity,
    ) -> Result<MemberIdentity, AppError> {
        let accounts = &self.consumers.accounts;
        let q = BanListQuery {
            subject: provider_subject(provider.as_str(), &v.subject),
            email: v.email.as_deref().map(canonical_email).unwrap_or_default(),
        };
        if accounts.is_banned(&q).await? {
            return Err(account_banned());
        }
        let existing = accounts
            .identity_by_subject(self.db.conn(), provider.as_str(), &v.subject)
            .await?;
        if let Some(e) = &existing
            && e.user_id != user_id
        {
            return Err(crate::domain::identity_in_use());
        }
        if existing.is_none() {
            let now = self.clock.now();
            accounts
                .create_identity(
                    self.db.conn(),
                    UserIdentity {
                        id: ids::new_string(),
                        user_id: user_id.to_owned(),
                        provider: provider.as_str().to_owned(),
                        provider_user_id: v.subject.clone(),
                        email: v.email.clone(),
                        email_verified: v.email_verified,
                        refresh_token_enc: None,
                        client_id: None,
                        created_at: now,
                        updated_at: now,
                    },
                )
                .await?;
        }
        self.my_identities(user_id)
            .await?
            .into_iter()
            .find(|r| r.provider == provider.as_str())
            .ok_or_else(not_found)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    fn verified(subject: &str) -> oxb_mod_auth_port::VerifiedIdentity {
        oxb_mod_auth_port::VerifiedIdentity {
            subject: subject.into(),
            email: Some("a@example.test".into()),
            email_verified: true,
            name: None,
        }
    }

    #[tokio::test]
    async fn link_identity_rules() {
        use crate::domain::provider_subject;
        use oxb_kernel_core::codes;
        let h = Harness::new();
        *h.accounts.verified.lock().unwrap() = Some(verified("g-1"));

        // new: created and answered
        let id = h.cases.link_google_identity("u1", "tok").await.unwrap();
        assert_eq!(
            (id.provider.as_str(), id.email.as_deref()),
            ("GOOGLE", Some("a@example.test"))
        );
        assert_eq!(h.accounts.identities.lock().unwrap().len(), 1);
        // already the member's: as is, nothing created
        let again = h.cases.link_google_identity("u1", "tok").await.unwrap();
        assert_eq!(again, id);
        assert_eq!(h.accounts.identities.lock().unwrap().len(), 1);
        // another member's subject
        let e = h.cases.link_google_identity("u2", "tok").await.unwrap_err();
        assert_eq!((e.status(), e.code()), (409, codes::IDENTITY_IN_USE));
        // ban list
        *h.accounts.verified.lock().unwrap() = Some(verified("g-bad"));
        h.accounts
            .banned_subjects
            .lock()
            .unwrap()
            .insert(provider_subject("GOOGLE", "g-bad"));
        let e = h.cases.link_google_identity("u1", "tok").await.unwrap_err();
        assert_eq!((e.status(), e.code()), (403, codes::ACCOUNT_BANNED));
        assert_eq!(h.accounts.identities.lock().unwrap().len(), 1);
    }
}
