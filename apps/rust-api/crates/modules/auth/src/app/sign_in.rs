//! The sign-in flow the verify and provider use cases share: the ban list (ACC-70), finding,
//! linking (ACC-15) or creating (ACC-10) the member, the session and the consent standing. The
//! Google sign-in goes through [`UseCases::sign_in`] too (EXC-2), and so does a password sign-up
//! (ACC-200, create only); a password sign-in of a known member takes
//! [`UseCases::sign_in_member`] (ACC-199).

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use oxb_infra_observability::analytics::Props;
use oxb_kernel_core::enums::{AuthProvider, ConsentDocument, MemberStatus};
use oxb_kernel_core::{AppError, codes, ids};
use oxb_kernel_db::ConstraintKind;
use oxb_mod_auth_port::{
    AppealOffer, AuthPayload, BanListQuery, ClientMeta, DeviceInput, SignedUp,
};
use oxb_mod_users_port::{AuthMember, CreateAuthMemberError};

use super::password::PasswordChange;
use super::{LegalVersions, UseCases};
use crate::domain::{
    Consent, DELETION_GRACE_DAYS, Identity, RESTORE_TOKEN_TTL, account_banned,
    account_pending_deletion, assert_sign_in_allowed, canonical_email, email_in_use,
    identity_in_use, invalid_id_token, new_opaque_token, non_empty, restore_key, to_auth_user,
};

/// The consent, device and client of a sign-in.
#[derive(Debug, Clone)]
pub struct SignInContext {
    pub consent: Option<LegalVersions>,
    pub device: DeviceInput,
    pub meta: ClientMeta,
}

/// A verified identity to sign in.
#[derive(Debug, Clone)]
pub struct VerifiedSignIn {
    pub provider: AuthProvider,
    pub subject: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub name: Option<String>,
    /// A password sign-up (ACC-200): the Argon2id hash stored with the new member. Such a sign-in
    /// only creates: an existing account for the address answers `EMAIL_IN_USE`.
    pub password_hash: Option<String>,
}

impl VerifiedSignIn {
    /// A checked provider token to sign in.
    pub(crate) fn from_identity(
        provider: AuthProvider,
        v: oxb_mod_auth_port::VerifiedIdentity,
    ) -> Self {
        Self {
            provider,
            subject: v.subject,
            email: v.email,
            email_verified: v.email_verified,
            name: v.name,
            password_hash: None,
        }
    }
}

/// A failure of resolving the member: a lost race of two first sign-ins is retried once.
enum Resolve {
    Conflict,
    Failed(AppError),
}

impl From<AppError> for Resolve {
    fn from(e: AppError) -> Self {
        Self::Failed(e)
    }
}

impl From<oxb_kernel_db::DbError> for Resolve {
    fn from(e: oxb_kernel_db::DbError) -> Self {
        if e.constraint_kind() == Some(ConstraintKind::Unique) {
            Self::Conflict
        } else {
            Self::Failed(e.into())
        }
    }
}

impl From<CreateAuthMemberError> for Resolve {
    fn from(e: CreateAuthMemberError) -> Self {
        match e {
            CreateAuthMemberError::Conflict => Self::Conflict,
            CreateAuthMemberError::Other(e) => Self::Failed(e),
        }
    }
}

/// `google:<sub>` (ACC-70).
fn provider_subject(p: AuthProvider, subject: &str) -> String {
    format!("{}:{subject}", p.as_str().to_lowercase())
}

/// A time in JSON (RFC 3339, UTC).
fn wire_time(t: DateTime<Utc>) -> String {
    t.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

impl UseCases {
    /// Signs a verified identity in: refused when on the ban list, otherwise the member found,
    /// linked or created, and a new session.
    pub async fn sign_in(
        &self,
        v: &VerifiedSignIn,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        let mut q = BanListQuery::default();
        if let Some(email) = &v.email {
            q.email = canonical_email(email);
        }
        match v.provider {
            AuthProvider::Email => {}
            p => q.subject = provider_subject(p, &v.subject),
        }
        if self.ban_list.is_banned(&q).await? {
            let offer = self.appeals.for_ban_list(&q).await;
            return Err(with_appeal(account_banned(), offer));
        }

        // Two first sign-ins raced: the loser finds the winner's rows on the second pass.
        let (member, is_new) = match self.resolve_member(v, sc).await {
            Ok(r) => r,
            Err(Resolve::Failed(e)) => return Err(e),
            Err(Resolve::Conflict) => match self.resolve_member(v, sc).await {
                Ok(r) => r,
                Err(Resolve::Failed(e)) => return Err(e),
                Err(Resolve::Conflict) => return Err(identity_in_use()),
            },
        };

        let method = if v.password_hash.is_some() {
            "password".to_owned()
        } else {
            v.provider.as_str().to_lowercase()
        };
        self.open_session(&member, is_new, &method, sc).await
    }

    /// Signs in a member a password already identified (ACC-199): the ban list by email, the
    /// member's status (deleted, suspended, banned) as any sign-in, then a new session. Never
    /// creates or links anything.
    pub(crate) async fn sign_in_member(
        &self,
        user_id: &str,
        email: &str,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        let q = BanListQuery {
            email: canonical_email(email),
            ..BanListQuery::default()
        };
        if self.ban_list.is_banned(&q).await? {
            let offer = self.appeals.for_ban_list(&q).await;
            return Err(with_appeal(account_banned(), offer));
        }
        let Some(member) = self.members.find(self.db.conn(), user_id).await? else {
            return Err(crate::domain::invalid_credentials());
        };
        let now = self.clock.now();
        if member.status == MemberStatus::Deleted.as_str() {
            return Err(self.refuse_deleted(&member, now).await);
        }
        if let Err(e) = assert_sign_in_allowed(&member, now) {
            if e.code() == codes::ACCOUNT_BANNED || e.code() == codes::ACCOUNT_SUSPENDED {
                let offer = self.appeals.for_user(&member.id).await;
                return Err(with_appeal(e, offer));
            }
            return Err(e);
        }
        self.open_session(&member, false, "password", sc).await
    }

    /// The session of a resolved member and the payload of a sign-in.
    async fn open_session(
        &self,
        member: &AuthMember,
        is_new: bool,
        method: &str,
        sc: &SignInContext,
    ) -> Result<AuthPayload, AppError> {
        let mut tx = self.db.begin().await?;
        let issued = self
            .create_session(&mut tx, &member.id, &sc.device, &sc.meta)
            .await?;
        tx.commit().await?;
        let method = method.to_owned();
        if is_new {
            let mut props = Props::new();
            props.insert("method".into(), method.clone().into());
            self.analytics.capture(&member.id, "signed_up", props);
        }
        let needs_consent = if is_new {
            false
        } else {
            !self.consents.has(&member.id).await?
        };
        tracing::info!(member_id = %member.id, method = %method, new = is_new, "auth: member signed in");
        Ok(AuthPayload {
            access_token: issued.access.value,
            refresh_token: issued.refresh_token,
            access_token_expires_at: issued.access.expires_at,
            user: to_auth_user(member),
            is_new_user: is_new,
            needs_consent,
        })
    }

    /// Finds the member of the identity, links by verified email (ACC-15) or creates one (ACC-10).
    async fn resolve_member(
        &self,
        v: &VerifiedSignIn,
        sc: &SignInContext,
    ) -> Result<(AuthMember, bool), Resolve> {
        let conn = self.db.conn();
        let identity = self
            .repo
            .find_identity(conn, v.provider.as_str(), &v.subject)
            .await?;
        let mut member = match &identity {
            Some(i) => self.members.find(self.db.conn(), &i.user_id).await?,
            None => None,
        };
        if member.is_none()
            && v.email_verified
            && let Some(email) = &v.email
        {
            member = self.member_by_verified_email(email).await?;
        }
        let now = self.clock.now();
        // ACC-200: a password sign-up never signs in to an existing account.
        if v.password_hash.is_some() && (identity.is_some() || member.is_some()) {
            return Err(email_in_use().into());
        }
        let Some(mut member) = member else {
            return self.create_member(v, sc, now).await;
        };
        if member.status == MemberStatus::Deleted.as_str() {
            return Err(self.refuse_deleted(&member, now).await.into());
        }
        if let Err(e) = assert_sign_in_allowed(&member, now) {
            if e.code() == codes::ACCOUNT_BANNED || e.code() == codes::ACCOUNT_SUSPENDED {
                let offer = self.appeals.for_user(&member.id).await;
                return Err(with_appeal(e, offer).into());
            }
            return Err(e.into());
        }
        if identity.is_none() {
            self.repo
                .create_identity(self.db.conn(), &new_identity(&member.id, v, now))
                .await?;
        }
        if let Some(i) = &identity
            && v.provider == AuthProvider::Email
            && v.email_verified
            && !i.email_verified
        {
            self.claim_unverified(&member.id, &i.id, now).await?;
        }
        if member.name.is_none()
            && let Some(name) = &v.name
        {
            self.members
                .set_name(self.db.conn(), &member.id, name)
                .await?;
            member.name = Some(name.clone());
        }
        Ok((member, false))
    }

    /// ACC-203: a code proved the inbox of an account a password sign-up made without
    /// verification. The address is now verified; the password, which whoever signed up chose,
    /// is removed and every session of the account ends, so a squatter keeps no way in.
    async fn claim_unverified(
        &self,
        user_id: &str,
        identity_id: &str,
        now: DateTime<Utc>,
    ) -> Result<(), AppError> {
        let mut tx = self.db.begin().await?;
        self.repo
            .mark_identity_verified(tx.conn(), identity_id, now)
            .await?;
        if self.repo.delete_password_hash(tx.conn(), user_id).await? {
            self.publish_password_changed(&mut tx, user_id, PasswordChange::Removed)
                .await?;
        }
        tx.commit().await?;
        self.revoke_all_sessions(user_id).await?;
        tracing::info!(target: "security", member_id = %user_id, "auth: unverified email claimed by a code; password removed");
        Ok(())
    }

    async fn member_by_verified_email(&self, email: &str) -> Result<Option<AuthMember>, AppError> {
        let Some(identity) = self
            .repo
            .find_identity_by_verified_email(self.db.conn(), email)
            .await?
        else {
            return Ok(None);
        };
        self.members.find(self.db.conn(), &identity.user_id).await
    }

    /// Inserts the member, its identity and the consent rows in one transaction and publishes
    /// `auth.signedUp` in its own savepoint: a lost event never fails the sign-in (ENG-589).
    async fn create_member(
        &self,
        v: &VerifiedSignIn,
        sc: &SignInContext,
        now: DateTime<Utc>,
    ) -> Result<(AuthMember, bool), Resolve> {
        // ACC-25: no member row without the current consent.
        self.consents.assert_current(sc.consent.as_ref()).await?;
        let Some(versions) = sc.consent.as_ref() else {
            return Err(invalid_id_token().into());
        };
        let Some(email) = v.email.clone() else {
            return Err(invalid_id_token().into());
        };
        let id = ids::new_string();
        let m = AuthMember {
            id: id.clone(),
            email,
            phone: None,
            name: v.name.clone(),
            status: MemberStatus::Onboarding.as_str().to_owned(),
            suspended_until: None,
            deleted_at: None,
            purge_after: None,
            purged_at: None,
            onboarding_completed_at: None,
            created_at: now,
            updated_at: now,
        };
        let consent = |document: ConsentDocument, version: &str| Consent {
            id: ids::new_string(),
            user_id: id.clone(),
            document: document.as_str().to_owned(),
            version: version.to_owned(),
            accepted_at: now,
            ip: non_empty(&sc.meta.ip),
            user_agent: non_empty(&sc.meta.user_agent),
            platform: non_empty(&sc.device.platform),
            app_version: sc.device.app_version.as_deref().and_then(non_empty),
            created_at: now,
        };
        let rows = [
            consent(ConsentDocument::Terms, &versions.terms),
            consent(ConsentDocument::Privacy, &versions.privacy),
        ];

        let mut tx = self.db.begin().await?;
        self.members.create(tx.conn(), &m).await?;
        self.repo
            .create_identity(tx.conn(), &new_identity(&id, v, now))
            .await?;
        self.repo.create_consents(tx.conn(), &rows).await?;
        let mut method = v.provider.as_str().to_lowercase();
        if let Some(hash) = &v.password_hash {
            self.repo
                .set_password_hash(tx.conn(), &id, hash, now)
                .await?;
            self.publish_password_changed(&mut tx, &id, PasswordChange::Set)
                .await?;
            method = "password".to_owned();
        }
        let event = SignedUp {
            user_id: id.clone(),
            method,
        };
        if let Err(e) = self.publish_in_savepoint(&mut tx, &event).await {
            tracing::error!(member_id = %id, error = %e, "auth: auth.signedUp not stored");
        }
        tx.commit().await?;
        Ok((m, true))
    }

    async fn publish_in_savepoint(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        event: &SignedUp,
    ) -> Result<(), AppError> {
        let mut sp = tx.nested().await?;
        self.publish_signed_up(&mut sp, event).await?;
        sp.commit().await?;
        Ok(())
    }

    /// `ACCOUNT_PENDING_DELETION` with a restore token for `restoreAccount` (ACC-62).
    async fn refuse_deleted(&self, m: &AuthMember, now: DateTime<Utc>) -> AppError {
        let grace = TimeDelta::days(DELETION_GRACE_DAYS);
        let purge_at = m
            .purge_after
            .or_else(|| m.deleted_at.map(|d| d + grace))
            .unwrap_or(now + grace);
        let mut token = None;
        if m.purged_at.is_none() && purge_at > now {
            let t = new_opaque_token();
            match self
                .cache
                .set(&restore_key(&t), m.id.as_bytes(), RESTORE_TOKEN_TTL)
                .await
            {
                Ok(()) => token = Some(t),
                // The client cannot offer restore this time; signing in again retries.
                Err(e) => tracing::warn!(error = %e, "auth: restore token not issued"),
            }
        }
        account_pending_deletion()
            .with_extra("purgeAt", wire_time(purge_at))
            .with_extra("restoreToken", token)
    }
}

/// Adds the appeal offer to a refusal; a failed lookup leaves the bare refusal.
fn with_appeal(refusal: AppError, offer: Result<AppealOffer, AppError>) -> AppError {
    match offer {
        Ok(o) => refusal
            .with_extra("appealStatus", o.appeal_status)
            .with_extra("reasonCategory", o.reason_category)
            .with_extra("appealToken", o.appeal_token),
        Err(e) => {
            tracing::warn!(error = %e, "auth: appeal offer failed");
            refusal
        }
    }
}

fn new_identity(user_id: &str, v: &VerifiedSignIn, now: DateTime<Utc>) -> Identity {
    Identity {
        id: ids::new_string(),
        user_id: user_id.to_owned(),
        provider: v.provider.as_str().to_owned(),
        provider_user_id: v.subject.clone(),
        email: v.email.clone(),
        email_verified: v.email_verified,
        refresh_token_enc: None,
        client_id: None,
        created_at: now,
        updated_at: now,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, member, sign_in_ctx};
    use oxb_kernel_core::Clock;
    use std::sync::atomic::Ordering;

    fn email(addr: &str) -> VerifiedSignIn {
        VerifiedSignIn {
            provider: AuthProvider::Email,
            subject: addr.into(),
            email: Some(addr.into()),
            email_verified: true,
            name: None,
            password_hash: None,
        }
    }

    fn identity(user: &str, provider: &str, subject: &str, mail: &str) -> Identity {
        let now = Utc::now();
        Identity {
            id: format!("i-{user}-{provider}"),
            user_id: user.into(),
            provider: provider.into(),
            provider_user_id: subject.into(),
            email: Some(mail.into()),
            email_verified: true,
            refresh_token_enc: None,
            client_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn ban_list() {
        let h = Harness::new();
        h.bans.banned.store(true, Ordering::SeqCst);
        let ctx = sign_in_ctx("d1");
        let google = VerifiedSignIn {
            provider: AuthProvider::Google,
            subject: "g1".into(),
            email: Some("A.B+x@Gmail.com".into()),
            email_verified: true,
            name: None,
            password_hash: None,
        };
        for v in [email("a@x.io"), google] {
            let e = h.cases.sign_in(&v, &ctx).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (403, "ACCOUNT_BANNED"));
            let extra = format!("{:?}", e.extra());
            for k in ["appealStatus", "reasonCategory", "appealToken"] {
                assert!(extra.contains(k), "{k} in {extra}");
            }
        }
        let asked = h.bans.asked.lock().unwrap().clone();
        assert_eq!(asked[0].email, "a@x.io");
        assert_eq!(asked[1].subject, "google:g1");
        assert_eq!(asked[1].email, canonical_email("A.B+x@Gmail.com"));
        // nothing was created
        assert!(h.members.rows.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn deleted_pending() {
        let h = Harness::new();
        let ctx = sign_in_ctx("d1");
        let mut m = member("u1", "a@x.io", "DELETED");
        m.deleted_at = Some(h.clock.now() - TimeDelta::days(1));
        h.members.put(m);
        h.repo
            .identities
            .lock()
            .unwrap()
            .push(identity("u1", "EMAIL", "a@x.io", "a@x.io"));
        let e = h.cases.sign_in(&email("a@x.io"), &ctx).await.unwrap_err();
        assert_eq!(e.code(), "ACCOUNT_PENDING_DELETION");
        let extra = format!("{:?}", e.extra());
        assert!(extra.contains("purgeAt"), "{extra}");
        assert!(extra.contains("restoreToken"), "{extra}");
        // the purge date is deletion + 30 days
        let want =
            wire_time(h.clock.now() - TimeDelta::days(1) + TimeDelta::days(DELETION_GRACE_DAYS));
        assert!(extra.contains(&want), "{want} in {extra}");
        // the token restores the member once
        let token = extra.split("restoreToken").nth(1).unwrap();
        let token = token.split('"').nth(2).unwrap().to_owned();
        let a = h.accounts();
        assert_eq!(
            a.redeem_restore_token(&token).await.unwrap().as_deref(),
            Some("u1")
        );
        // a purged member gets no token
        let h = Harness::new();
        let mut m = member("u1", "a@x.io", "DELETED");
        m.deleted_at = Some(h.clock.now() - TimeDelta::days(40));
        m.purged_at = Some(h.clock.now() - TimeDelta::days(1));
        h.members.put(m);
        h.repo
            .identities
            .lock()
            .unwrap()
            .push(identity("u1", "EMAIL", "a@x.io", "a@x.io"));
        let e = h.cases.sign_in(&email("a@x.io"), &ctx).await.unwrap_err();
        assert_eq!(e.code(), "ACCOUNT_PENDING_DELETION");
    }
}
