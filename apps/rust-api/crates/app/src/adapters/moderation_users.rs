//! `oxb_mod_moderation` consumes the account state of members and their sessions (ENG-583).
//!
//! The status transition runs inside the decision's transaction, so it reads and writes the `users`
//! table directly (the accepted precedent of `safety_users.rs`); the sessions are revoked through the
//! auth accounts provider, built on first use so the auth ↔ users ↔ moderation cycle never closes at
//! boot (see `users_auth.rs`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{AuthProvider, MemberStatus};
use oxb_kernel_db::{Conn, Db, DbError, Tx, first};
use oxb_kernel_platform::Deps;
use oxb_mod_auth::AccountsProvider;
use oxb_mod_moderation::domain::ban::{KIND_EMAIL, KIND_PHONE, KIND_PROVIDER_SUBJECT};
use oxb_mod_moderation::domain::{IdentityValue, MemberState, Transition};
use oxb_mod_moderation::{Accounts, MemberInfo};

use super::{AuthAppConfig, AuthModeration, AuthUsers};

pub struct ModerationUsers {
    deps: Deps,
    db: Db,
    auth: OnceLock<Arc<AccountsProvider>>,
}

impl ModerationUsers {
    pub fn new(deps: &Deps) -> Self {
        Self {
            deps: deps.clone(),
            db: deps.db.clone(),
            auth: OnceLock::new(),
        }
    }

    fn auth(&self) -> &Arc<AccountsProvider> {
        self.auth.get_or_init(|| {
            oxb_mod_auth::accounts_provider(
                &self.deps,
                oxb_mod_auth::Consumers {
                    members: Arc::new(AuthUsers::new(&self.deps)),
                    legal: Arc::new(AuthAppConfig::new(&self.deps)),
                    ban_list: Arc::new(AuthModeration::new(&self.deps)),
                    appeals: Arc::new(AuthModeration::new(&self.deps)),
                },
            )
        })
    }
}

/// The ban-list form of an address (ACC-73): lowercase, no `+tag`, gmail dots removed.
fn canonical_email(raw: &str) -> String {
    let lower = raw.trim().to_lowercase();
    let (local, domain) = lower.split_once('@').unwrap_or((lower.as_str(), ""));
    let name = local.split('+').next().unwrap_or("");
    if domain == "gmail.com" || domain == "googlemail.com" {
        format!("{}@gmail.com", name.replace('.', ""))
    } else {
        format!("{name}@{domain}")
    }
}

fn canonical_phone(raw: &str) -> String {
    raw.chars()
        .filter(|c| *c == '+' || c.is_ascii_digit())
        .collect()
}

#[async_trait]
impl Accounts for ModerationUsers {
    async fn state(&self, conn: Conn<'_>, user_id: &str) -> Result<Option<MemberState>, AppError> {
        let q = sqlx::query_as::<_, (String, Option<DateTime<Utc>>, bool)>(
            "SELECT status, suspended_until, onboarding_completed_at IS NOT NULL \
             FROM users WHERE id = $1::uuid AND purged_at IS NULL",
        )
        .bind(user_id);
        Ok(first(conn, q)
            .await?
            .map(
                |(status, suspended_until, onboarding_completed)| MemberState {
                    status,
                    suspended_until,
                    onboarding_completed,
                },
            ))
    }

    async fn states(&self, user_ids: &[String]) -> Result<HashMap<String, MemberInfo>, AppError> {
        if user_ids.is_empty() {
            return Ok(HashMap::new());
        }
        let q = sqlx::query_as::<
            _,
            (
                String,
                Option<String>,
                String,
                Option<String>,
                Option<String>,
                Option<DateTime<Utc>>,
            ),
        >(
            "SELECT id::text, first_name, status, email, locale, suspended_until \
             FROM users WHERE id = ANY($1::uuid[]) AND purged_at IS NULL",
        )
        .bind(user_ids);
        let mut guard = self.db.conn().acquire().await?;
        let rows = q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)?;
        Ok(rows
            .into_iter()
            .map(|(id, name, status, email, locale, suspended_until)| {
                (
                    id,
                    MemberInfo {
                        name,
                        status,
                        email: email.unwrap_or_default(),
                        locale: locale.unwrap_or_else(|| "en".to_owned()),
                        suspended_until,
                    },
                )
            })
            .collect())
    }

    async fn set_status(
        &self,
        tx: &mut Tx<'_>,
        user_id: &str,
        to: &Transition,
    ) -> Result<(), AppError> {
        let deleted = MemberStatus::Deleted.as_str();
        let q = sqlx::query(
            "UPDATE users SET \
               status = CASE WHEN status = $4 THEN status ELSE $2 END, \
               status_before_deletion = CASE WHEN status = $4 THEN $2 ELSE status_before_deletion END, \
               suspended_until = $3, updated_at = now() \
             WHERE id = $1::uuid",
        )
        .bind(user_id)
        .bind(&to.status)
        .bind(to.suspended_until)
        .bind(deleted);
        let mut guard = tx.conn().acquire().await?;
        q.execute(&mut *guard).await.map_err(DbError::from_sqlx)?;
        Ok(())
    }

    async fn identity_values(&self, user_id: &str) -> Result<Vec<IdentityValue>, AppError> {
        let user =
            sqlx::query_as::<_, (Option<String>,)>("SELECT email FROM users WHERE id = $1::uuid")
                .bind(user_id);
        let mut emails: Vec<String> = first(self.db.conn(), user)
            .await?
            .and_then(|r| r.0)
            .into_iter()
            .collect();
        let rows = {
            let q = sqlx::query_as::<_, (String, String, Option<String>)>(
                "SELECT provider, provider_user_id, email FROM identities WHERE user_id = $1::uuid",
            )
            .bind(user_id);
            let mut guard = self.db.conn().acquire().await?;
            q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)?
        };
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        let mut add = |kind: &str, value: String| {
            if seen.insert(value.clone()) {
                out.push(IdentityValue {
                    kind: kind.to_owned(),
                    value,
                });
            }
        };
        for (provider, subject, email) in &rows {
            emails.extend(email.clone());
            if provider == AuthProvider::Phone.as_str() {
                add(KIND_PHONE, canonical_phone(subject));
            } else if provider != AuthProvider::Email.as_str() {
                add(
                    KIND_PROVIDER_SUBJECT,
                    format!("{}:{subject}", provider.to_lowercase()),
                );
            }
        }
        for e in emails {
            if e.contains('@') && !e.ends_with(".invalid") {
                add(KIND_EMAIL, canonical_email(&e));
            }
        }
        Ok(out)
    }

    async fn expired_suspensions(
        &self,
        now: DateTime<Utc>,
        limit: i64,
    ) -> Result<Vec<String>, AppError> {
        let q = sqlx::query_as::<_, (String,)>(
            "SELECT id::text FROM users WHERE status = $1 AND suspended_until <= $2 \
             AND purged_at IS NULL ORDER BY suspended_until LIMIT $3",
        )
        .bind(MemberStatus::Suspended.as_str())
        .bind(now)
        .bind(limit);
        let mut guard = self.db.conn().acquire().await?;
        let rows = q.fetch_all(&mut *guard).await.map_err(DbError::from_sqlx)?;
        Ok(rows.into_iter().map(|r| r.0).collect())
    }

    async fn revoke_sessions(&self, user_id: &str) -> Result<(), AppError> {
        self.auth().revoke_all_sessions(user_id).await
    }
}
