//! The provider the chats module reads members through (CHA-28, CHA-52, CHA-105, ADM-40). It
//! answers in the DTOs of `oxb_mod_users_port`; RB-7.4 adapts it to the trait chats declares.

use std::collections::HashMap;
use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_mod_users_port::chats::ChatMember;

use super::UseCases;

/// Gives the chats module the members it shows in a chat.
pub struct ChatsReadsProvider {
    cases: Arc<UseCases>,
}

impl ChatsReadsProvider {
    pub(crate) fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The members among `ids`, keyed by id; an unknown id is missing. One query.
    pub async fn chat_members(
        &self,
        ids: &[String],
    ) -> Result<HashMap<String, ChatMember>, AppError> {
        let rows = self
            .cases
            .repo
            .find_users(self.cases.db.conn(), ids)
            .await?;
        Ok(rows
            .into_iter()
            .map(|u| {
                (
                    u.id,
                    ChatMember {
                        status: u.status,
                        first_name: u.first_name,
                        locale: u.locale,
                    },
                )
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    #[tokio::test]
    async fn chat_members_repo() {
        use super::ChatsReadsProvider;
        let Some((h, db)) = Harness::pg() else { return };
        let p = ChatsReadsProvider::new(h.cases.clone());
        let (a, b) = (
            seed_member(&db, "ACTIVE").await,
            seed_member(&db, "SUSPENDED").await,
        );
        let ghost = oxb_kernel_core::ids::new_string();
        let got = p
            .chat_members(&[a.clone(), b.clone(), ghost.clone(), "bad".into()])
            .await
            .unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[&a].status, "ACTIVE");
        assert_eq!(got[&a].first_name.as_deref(), Some("Lan"));
        assert_eq!(got[&a].locale, "en");
        assert_eq!(got[&b].status, "SUSPENDED");
        assert!(!got.contains_key(&ghost));
    }
}
