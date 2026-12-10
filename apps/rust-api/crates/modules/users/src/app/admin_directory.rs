//! The provider the admin console reads members through (ADM-8..10, `adapters_admin.go`). It
//! answers in its own types; `oxb_app` adapts it to the traits `oxb_mod_admin` declares.

use std::sync::Arc;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::MemberStatus;
use oxb_kernel_core::paging::{self, Page, PageInput};
use oxb_kernel_core::{AppError, codes, ids};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{AdminUserQuery, UseCases};
use crate::domain::User;

/// The filter of the console member search.
#[derive(Debug, Clone, Default)]
pub struct AdminSearch {
    pub query: String,
    pub status: Option<MemberStatus>,
    /// `user:read_private`: the email is shown whole and searchable.
    pub can_see_private: bool,
    pub page: PageInput,
}

/// One row of the member search.
#[derive(Debug, Clone, PartialEq)]
pub struct AdminListItem {
    pub id: String,
    pub email: Option<String>,
    pub first_name: Option<String>,
    pub status: String,
    pub deleted: bool,
    pub created_at: DateTime<Utc>,
}

/// The keyset inside the cursor: `{"id": ...}`.
#[derive(Serialize, Deserialize)]
struct Cursor {
    id: String,
}

/// `ab***@example.com`: enough to recognise an address, not to read it.
pub fn mask_email(email: &str) -> String {
    let (local, domain) = email.split_once('@').unwrap_or((email, ""));
    let head: String = local.chars().take(2).collect();
    format!("{head}***@{domain}")
}

fn is_deleted(u: &User) -> bool {
    u.deleted_at.is_some() || u.status == MemberStatus::Deleted.as_str()
}

/// Gives the admin module the member search and the users sections of the detail.
pub struct AdminDirectoryProvider {
    cases: Arc<UseCases>,
}

impl AdminDirectoryProvider {
    /// The provider on the use cases.
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The member search: member id, first name prefix; email and provider subject need
    /// `user:read_private`. Newest first, cursor paged (ADM-8..10).
    pub async fn search(&self, f: AdminSearch) -> Result<Page<AdminListItem>, AppError> {
        let c = &self.cases;
        let mut q = AdminUserQuery {
            status: f.status.map(|s| s.as_str().to_owned()),
            ..Default::default()
        };
        let text = f.query.trim();
        if !text.is_empty() {
            if text.contains('@') {
                if !f.can_see_private {
                    return Err(AppError::forbidden(
                        codes::PERMISSION_REQUIRED,
                        "user:read_private is required",
                    ));
                }
                q.email = Some(text.to_lowercase());
            } else if ids::valid(text) {
                q.ids = Some(vec![text.to_lowercase()]);
            } else {
                q.first_name_prefix = text.to_owned();
                if f.can_see_private {
                    q.or_ids = c
                        .consumers
                        .accounts
                        .user_ids_by_subject(c.db.conn(), text)
                        .await?;
                }
            }
        }
        if let Some(after) = f.page.after() {
            q.after_id = Some(paging::decode::<Cursor>(after)?.id);
        }
        let items = self.scan(q, &f).await?;
        paging::build(items, &f.page, |r| Cursor { id: r.id.clone() })
    }

    /// Reads members newest first in batches and stops at one row past the page.
    async fn scan(
        &self,
        mut q: AdminUserQuery,
        f: &AdminSearch,
    ) -> Result<Vec<AdminListItem>, AppError> {
        let c = &self.cases;
        let want = f.page.fetch_limit();
        let batch = want.max(100);
        let mut items: Vec<AdminListItem> = Vec::new();
        while items.len() < want {
            q.limit = i64::try_from(batch).unwrap_or(100);
            let rows = c.repo.search_users(c.db.conn(), &q).await?;
            if rows.is_empty() {
                break;
            }
            for u in &rows {
                if items.len() == want {
                    break;
                }
                items.push(item(u, f.can_see_private));
            }
            if rows.len() < batch {
                break;
            }
            q.after_id = rows.last().map(|u| u.id.clone());
        }
        Ok(items)
    }

    /// Whether the member exists.
    pub async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        if !ids::valid(user_id) {
            return Ok(false);
        }
        let row = self
            .cases
            .repo
            .find_user(self.cases.db.conn(), user_id)
            .await?;
        Ok(row.is_some())
    }

    /// The `account` section; `null` when there is no such member.
    pub async fn account(&self, user_id: &str, can_see_private: bool) -> Result<Value, AppError> {
        let c = &self.cases;
        let Some(u) = c.repo.find_user(c.db.conn(), user_id).await? else {
            return Ok(Value::Null);
        };
        let mut info = json!({
            "status": u.status,
            "suspendedUntil": u.suspended_until,
            "createdAt": u.created_at,
            "lastActiveAt": u.last_active_at,
            "deletedAt": u.deleted_at,
            "purgeAfter": u.purge_after,
            "email": Value::Null,
            "signInMethods": [],
        });
        if is_deleted(&u) {
            return Ok(info);
        }
        let mask = |e: &str| {
            if can_see_private {
                e.to_owned()
            } else {
                mask_email(e)
            }
        };
        let identities = c
            .consumers
            .accounts
            .identities(c.db.conn(), user_id)
            .await?;
        let methods: Vec<Value> = identities
            .iter()
            .map(|i| {
                json!({
                    "provider": i.provider,
                    "email": i.email.as_deref().map(mask),
                    "createdAt": i.created_at,
                })
            })
            .collect();
        info["email"] = json!(mask(&u.email));
        info["signInMethods"] = Value::Array(methods);
        Ok(info)
    }

    /// The `member` section; `null` when there is no such member, empty for a deleted account.
    pub async fn member(&self, user_id: &str) -> Result<Value, AppError> {
        let c = &self.cases;
        let Some(u) = c.repo.find_user(c.db.conn(), user_id).await? else {
            return Ok(Value::Null);
        };
        if is_deleted(&u) {
            return Ok(json!({ "firstName": Value::Null, "locale": Value::Null, "paused": false }));
        }
        Ok(json!({
            "firstName": u.first_name,
            "locale": u.locale,
            "paused": u.status == MemberStatus::Paused.as_str(),
        }))
    }

    /// The `sessions` section: the active sessions, empty without `user:read_private`.
    pub async fn sessions(&self, user_id: &str, can_see_private: bool) -> Result<Value, AppError> {
        if !can_see_private {
            return Ok(json!([]));
        }
        let c = &self.cases;
        let rows = c
            .consumers
            .accounts
            .active_sessions(c.db.conn(), user_id)
            .await?;
        let out: Vec<Value> = rows
            .into_iter()
            .map(|s| {
                json!({
                    "id": s.id,
                    "deviceName": s.device_name,
                    "platform": s.platform,
                    "appVersion": s.app_version,
                    "ip": s.ip,
                    "lastUsedAt": s.last_used_at,
                    "createdAt": s.created_at,
                })
            })
            .collect();
        Ok(Value::Array(out))
    }
}

fn item(u: &User, can_see_private: bool) -> AdminListItem {
    let deleted = is_deleted(u);
    let mut row = AdminListItem {
        id: u.id.clone(),
        email: None,
        first_name: None,
        status: u.status.clone(),
        deleted,
        created_at: u.created_at,
    };
    // ADM-10: a deleted account shows no content.
    if !deleted {
        row.first_name = u.first_name.clone();
        row.email = Some(if can_see_private {
            u.email.clone()
        } else {
            mask_email(&u.email)
        });
    }
    row
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;

    #[tokio::test]
    async fn admin_sections_rules() {
        use super::AdminDirectoryProvider;
        use serde_json::json;
        let h = Harness::new();
        h.repo.put(user("live"));
        let mut gone = user("gone");
        gone.status = "DELETED".into();
        gone.deleted_at = Some(h.clock.now());
        h.repo.put(gone);
        let p = AdminDirectoryProvider::new(h.cases.clone());

        // unknown member: null sections, exists is false
        assert!(!p.exists("nope").await.unwrap());
        assert!(p.account("nope", true).await.unwrap().is_null());
        assert!(p.member("nope").await.unwrap().is_null());

        // live member: the email is masked without user:read_private
        let masked = p.account("live", false).await.unwrap();
        let shown = p.account("live", true).await.unwrap();
        assert_eq!(shown["email"], json!("live@example.test"));
        assert_ne!(masked["email"], shown["email"]);
        assert_eq!(shown["status"], json!("ACTIVE"));
        assert_eq!(
            p.member("live").await.unwrap(),
            json!({"firstName": "Lan", "locale": "en", "paused": false})
        );
        // sessions are empty without user:read_private (the fake would panic if it were asked)
        assert_eq!(p.sessions("live", false).await.unwrap(), json!([]));

        // deleted member: no contact content
        let a = p.account("gone", true).await.unwrap();
        assert_eq!(
            (a["email"].clone(), a["signInMethods"].clone()),
            (json!(null), json!([]))
        );
        assert_eq!(a["status"], json!("DELETED"));
        assert_eq!(
            p.member("gone").await.unwrap(),
            json!({"firstName": null, "locale": null, "paused": false})
        );
    }
}
