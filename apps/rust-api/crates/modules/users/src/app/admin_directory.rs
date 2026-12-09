//! The provider the admin console reads members through (ADM-8..10, `adapters_admin.go`). It
//! answers in its own types; `oxb_app` adapts it to the traits `oxb_mod_admin` declares.

use std::collections::HashSet;
use std::sync::Arc;

use chrono::{DateTime, Utc};
use oxb_kernel_core::enums::{MemberStatus, SubscriptionTier};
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
    pub tier: Option<SubscriptionTier>,
    pub flagged: Option<bool>,
    pub has_open_report: Option<bool>,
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
    pub flagged: bool,
    pub has_open_report: bool,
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

/// The owners' answers for one batch of members.
struct Marks {
    paid: HashSet<String>,
    flagged: HashSet<String>,
    reported: HashSet<String>,
}

impl Marks {
    /// True when the member fails the tier, flagged or open-report filter.
    fn rejects(&self, id: &str, f: &AdminSearch) -> bool {
        let paid = self.paid.contains(id);
        match f.tier {
            Some(SubscriptionTier::Free) if paid => return true,
            Some(SubscriptionTier::Premium) if !paid => return true,
            _ => {}
        }
        if f.flagged
            .is_some_and(|want| self.flagged.contains(id) != want)
        {
            return true;
        }
        f.has_open_report
            .is_some_and(|want| self.reported.contains(id) != want)
    }
}

/// Gives the admin module the member search and the users sections of the detail.
pub struct AdminDirectoryProvider {
    cases: Arc<UseCases>,
}

impl AdminDirectoryProvider {
    pub(crate) fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The member search: member id, report id, first name prefix; email and provider subject need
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
                let id = text.to_lowercase();
                let mut want = vec![id.clone()];
                if let Some(reported) = c.consumers.admin_index.reported_user_of(&id).await? {
                    want.push(reported);
                }
                q.ids = Some(want);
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

    /// Reads members newest first in batches, keeps the ones the tier, flagged and open-report
    /// filters accept and stops at one row past the page.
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
            let batch_ids: Vec<String> = rows.iter().map(|u| u.id.clone()).collect();
            let marks = self.marks(&batch_ids, f.tier).await?;
            for u in &rows {
                if items.len() == want {
                    break;
                }
                if marks.rejects(&u.id, f) {
                    continue;
                }
                items.push(item(u, f.can_see_private, &marks));
            }
            if rows.len() < batch {
                break;
            }
            q.after_id = rows.last().map(|u| u.id.clone());
        }
        Ok(items)
    }

    async fn marks(
        &self,
        batch_ids: &[String],
        tier: Option<SubscriptionTier>,
    ) -> Result<Marks, AppError> {
        let index = &self.cases.consumers.admin_index;
        let paid = match tier {
            None => HashSet::new(),
            // Free is every member without a paid entitlement of any tier.
            Some(SubscriptionTier::Free) => index.paid_among(batch_ids, None).await?,
            Some(t) => index.paid_among(batch_ids, Some(t.as_str())).await?,
        };
        Ok(Marks {
            paid,
            flagged: index.flagged_among(batch_ids).await?,
            reported: index.open_reported_among(batch_ids).await?,
        })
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

fn item(u: &User, can_see_private: bool, marks: &Marks) -> AdminListItem {
    let deleted = is_deleted(u);
    let mut row = AdminListItem {
        id: u.id.clone(),
        email: None,
        first_name: None,
        status: u.status.clone(),
        deleted,
        created_at: u.created_at,
        flagged: marks.flagged.contains(&u.id),
        has_open_report: marks.reported.contains(&u.id),
    };
    // ADM-10: a deleted account shows no content, only its moderation history.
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
    async fn admin_search_rules() {
        use super::{AdminDirectoryProvider, AdminSearch};
        use oxb_kernel_core::enums::{MemberStatus, SubscriptionTier};
        use oxb_kernel_core::paging::PageInput;
        let Some((h, db)) = Harness::pg() else { return };
        let p = AdminDirectoryProvider::new(h.cases.clone());
        let tag = oxb_kernel_core::ids::new_string()[24..].to_owned();
        let name = |s: &str| format!("Qz{tag}{s}");
        let mk = |status: &'static str, n: String| {
            let db = db.clone();
            async move {
                let id = oxb_kernel_testkit::seed_user_with(
                    &db,
                    &oxb_kernel_testkit::email("adm"),
                    status,
                )
                .await;
                oxb_kernel_testkit::exec(
                    &db,
                    "UPDATE users SET first_name = $2 WHERE id = $1::uuid",
                    &[(&id).into(), (&n).into()],
                )
                .await;
                id
            }
        };
        let (a, b, c) = (
            mk("ACTIVE", name("a")).await,
            mk("ACTIVE", name("b")).await,
            mk("SUSPENDED", name("c")).await,
        );
        let gone = mk("ACTIVE", name("d")).await;
        h.cases.delete_account(&gone, None).await.unwrap();
        let search = |q: &str| AdminSearch {
            query: q.to_owned(),
            can_see_private: true,
            page: PageInput {
                first: 20,
                after: None,
            },
            ..Default::default()
        };
        let ids_of = |page: &oxb_kernel_core::paging::Page<super::AdminListItem>| {
            page.data.iter().map(|i| i.id.clone()).collect::<Vec<_>>()
        };

        // First name prefix (case-insensitive), newest id first.
        let by_name = p.search(search(&format!("qz{tag}"))).await.unwrap();
        let mut want = vec![a.clone(), b.clone(), c.clone(), gone.clone()];
        want.sort();
        want.reverse();
        assert_eq!(ids_of(&by_name), want);
        // Member id, and the member a report id points to.
        assert_eq!(
            ids_of(&p.search(search(&a)).await.unwrap()),
            vec![a.clone()]
        );
        let report = oxb_kernel_core::ids::new_string();
        h.admin_index
            .reports
            .lock()
            .unwrap()
            .insert(report.clone(), b.clone());
        assert_eq!(
            ids_of(&p.search(search(&report)).await.unwrap()),
            vec![b.clone()]
        );
        // Email: whole for read_private, refused without.
        let mail = db_email(&db, &a).await;
        assert_eq!(
            ids_of(&p.search(search(&mail.to_uppercase())).await.unwrap()),
            vec![a.clone()]
        );
        let mut no_private = search(&mail);
        no_private.can_see_private = false;
        assert!(p.search(no_private).await.is_err());
        // Status.
        let mut s = search(&format!("qz{tag}"));
        s.status = Some(MemberStatus::Suspended);
        assert_eq!(ids_of(&p.search(s).await.unwrap()), vec![c.clone()]);
        // Keyset on the id: two per page, then the rest.
        let mut s = search(&format!("qz{tag}"));
        s.page = PageInput {
            first: 2,
            after: None,
        };
        let first = p.search(s.clone()).await.unwrap();
        assert_eq!(ids_of(&first), want[..2].to_vec());
        assert!(first.page_info.has_next_page);
        s.page.after = first.page_info.end_cursor.clone();
        let second = p.search(s).await.unwrap();
        assert_eq!(ids_of(&second), want[2..].to_vec());
        assert!(!second.page_info.has_next_page);
        // Marks: tier, flagged and open report.
        h.admin_index.paid.lock().unwrap().insert(a.clone());
        h.admin_index.flagged.lock().unwrap().insert(b.clone());
        h.admin_index.reported.lock().unwrap().insert(b.clone());
        let mut s = search(&format!("qz{tag}"));
        s.tier = Some(SubscriptionTier::Premium);
        assert_eq!(ids_of(&p.search(s.clone()).await.unwrap()), vec![a.clone()]);
        s.tier = Some(SubscriptionTier::Free);
        assert!(!ids_of(&p.search(s).await.unwrap()).contains(&a));
        let mut s = search(&format!("qz{tag}"));
        s.flagged = Some(true);
        let flagged = p.search(s).await.unwrap();
        assert_eq!(ids_of(&flagged), vec![b.clone()]);
        assert!(flagged.data[0].flagged && flagged.data[0].has_open_report);
        let mut s = search(&format!("qz{tag}"));
        s.has_open_report = Some(false);
        assert!(!ids_of(&p.search(s).await.unwrap()).contains(&b));
        // A deleted account shows no content.
        let row = by_name.data.iter().find(|i| i.id == gone).unwrap();
        assert!(row.deleted && row.email.is_none() && row.first_name.is_none());
        let live = by_name.data.iter().find(|i| i.id == a).unwrap();
        assert_eq!(live.first_name.as_deref(), Some(name("a").as_str()));
    }

    async fn db_email(db: &oxb_kernel_db::Db, id: &str) -> String {
        oxb_kernel_testkit::fetch_string(
            db,
            "SELECT email FROM users WHERE id = $1::uuid",
            &[id.into()],
        )
        .await
    }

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
