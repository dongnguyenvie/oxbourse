//! `adminBanEntries` (MOD-22): the ban list, newest first.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::paging::{self, PageInput};
use oxb_kernel_core::{AppError, Page};
use serde::{Deserialize, Serialize};

use super::UseCases;
use crate::domain::BanEntry;
use crate::domain::ban;

/// A ban entry as staff see it: the hash prefix and the actor's email, never the value.
#[derive(Debug, Clone, PartialEq)]
pub struct BanEntryView {
    pub entry: BanEntry,
    pub hash_prefix: String,
    pub actor_email: Option<String>,
}

pub type BanEntriesPage = Page<BanEntryView>;

#[derive(Serialize, Deserialize)]
struct Cursor {
    #[serde(rename = "At")]
    at: DateTime<Utc>,
    #[serde(rename = "ID")]
    id: String,
}

impl UseCases {
    pub(super) fn ban_view(
        &self,
        entry: BanEntry,
        emails: &HashMap<String, String>,
    ) -> BanEntryView {
        BanEntryView {
            hash_prefix: ban::prefix(&entry.value_hash),
            actor_email: entry.actor_id.as_ref().and_then(|a| emails.get(a)).cloned(),
            entry,
        }
    }

    pub(super) async fn ban_views(
        &self,
        entries: Vec<BanEntry>,
    ) -> Result<Vec<BanEntryView>, AppError> {
        let actors: Vec<String> = entries.iter().filter_map(|e| e.actor_id.clone()).collect();
        let emails = if actors.is_empty() {
            HashMap::new()
        } else {
            self.consumers.staff.emails(&actors).await?
        };
        Ok(entries
            .into_iter()
            .map(|e| self.ban_view(e, &emails))
            .collect())
    }

    /// One page of the list.
    pub async fn admin_ban_entries(&self, input: PageInput) -> Result<BanEntriesPage, AppError> {
        let after = match input.after() {
            Some(c) => {
                let c: Cursor = paging::decode(c)?;
                Some((c.at, c.id))
            }
            None => None,
        };
        let rows = self
            .repo
            .ban_entries(self.db.conn(), after, input.fetch_limit() as i64)
            .await?;
        let page = paging::build(rows, &input, |e| Cursor {
            at: e.created_at,
            id: e.id.clone(),
        })?;
        Ok(Page {
            data: self.ban_views(page.data).await?,
            page_info: page.page_info,
        })
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use oxb_kernel_core::PageInput;

    use crate::app::testing::{Harness, new_id};
    use crate::app::{AddBanEntryInput, Meta};

    #[tokio::test]
    async fn admin_ban_entries_rules() {
        let Some(h) = Harness::with_db() else { return };
        let staff = h.staffer("staff@example.test");
        let meta = Meta::default();
        // Far ahead of every other test and of earlier runs (one second per millisecond of real time):
        // these are the newest entries of the table.
        let wall = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        h.clock.advance(Duration::seconds(wall));
        let mut ids = Vec::new();
        for _ in 0..3 {
            h.clock.advance(Duration::seconds(1));
            let v = h
                .cases
                .admin_add_ban_entry(
                    &staff,
                    AddBanEntryInput {
                        kind: "EMAIL".into(),
                        value: format!("list.{}@example.test", new_id()),
                        reason: "SPAM".into(),
                        note: "a long enough note".into(),
                    },
                    &meta,
                )
                .await
                .unwrap();
            ids.push(v.entry.id);
        }
        let first = h
            .cases
            .admin_ban_entries(PageInput {
                first: 2,
                after: None,
            })
            .await
            .unwrap();
        let got: Vec<_> = first.data.iter().map(|v| v.entry.id.clone()).collect();
        assert_eq!(got, vec![ids[2].clone(), ids[1].clone()]);
        assert!(first.page_info.has_next_page);
        assert!(!first.page_info.has_previous_page);
        assert_eq!(
            first.data[0].actor_email.as_deref(),
            Some("staff@example.test")
        );
        let second = h
            .cases
            .admin_ban_entries(PageInput {
                first: 1,
                after: first.page_info.end_cursor.clone(),
            })
            .await
            .unwrap();
        assert_eq!(second.data[0].entry.id, ids[0]);
        assert!(second.page_info.has_previous_page);
        let e = h
            .cases
            .admin_ban_entries(PageInput {
                first: 2,
                after: Some("%%%".into()),
            })
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "INVALID_CURSOR"));
    }
}
