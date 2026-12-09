//! `oxb_mod_safety` consumes members, profile snapshots, chats and the object store (ENG-583).
//!
//! Members and the profile text read the `users` table directly: the users crate has no provider
//! for the status transition safety needs inside its own transaction.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_storage::ObjectStore;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Db, DbError, first};
use oxb_kernel_platform::Deps;
use oxb_mod_photos::PhotosProvider;

use super::UsersPhotos;
use oxb_mod_safety::{
    ChatMessage, Consumers, Conversations, Members, Objects, ProfileText, Snapshots, SourcePhoto,
};

/// The consumers of the safety module, bound to the platform.
pub fn consumers(deps: &Deps) -> Consumers {
    Consumers {
        members: Arc::new(SafetyMembers::new(deps)),
        snapshots: Arc::new(SafetyMembers::new(deps)),
        conversations: Arc::new(SafetyChats::new(deps)),
        objects: Arc::new(SafetyObjects {
            storage: deps.storage.clone(),
        }),
    }
}

/// Members and their profile text.
pub struct SafetyMembers {
    db: Db,
    photos: Arc<PhotosProvider>,
}

impl SafetyMembers {
    pub fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            photos: UsersPhotos::new(deps).provider(),
        }
    }
}

#[async_trait]
impl Members for SafetyMembers {
    async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        let q = sqlx::query_as::<_, (i32,)>(
            "SELECT 1 FROM users WHERE id = $1::uuid AND purged_at IS NULL",
        )
        .bind(user_id);
        Ok(first(self.db.conn(), q).await?.is_some())
    }

    async fn status(&self, user_id: &str) -> Result<Option<String>, AppError> {
        let q = sqlx::query_as::<_, (String,)>("SELECT status FROM users WHERE id = $1::uuid")
            .bind(user_id);
        Ok(first(self.db.conn(), q).await?.map(|r| r.0))
    }

    async fn transition_status(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        from: &str,
        to: &str,
    ) -> Result<bool, AppError> {
        let q = sqlx::query(
            "UPDATE users SET status = $3, updated_at = now() WHERE id = $1::uuid AND status = $2",
        )
        .bind(user_id)
        .bind(from)
        .bind(to);
        let mut guard = conn.acquire().await?;
        let done = q
            .execute(&mut *guard)
            .await
            .map_err(DbError::from_sqlx)?
            .rows_affected();
        Ok(done > 0)
    }
}

#[async_trait]
impl Snapshots for SafetyMembers {
    async fn snapshot(
        &self,
        user_id: &str,
    ) -> Result<(Option<ProfileText>, Vec<SourcePhoto>), AppError> {
        let q = sqlx::query_as::<_, (Option<String>,)>(
            "SELECT first_name FROM users WHERE id = $1::uuid AND purged_at IS NULL",
        )
        .bind(user_id);
        let text = first(self.db.conn(), q)
            .await?
            .map(|r| ProfileText { first_name: r.0 });
        let photos = self
            .photos
            .live_photos(user_id)
            .await?
            .into_iter()
            .map(|p| SourcePhoto {
                id: p.id,
                position: p.position,
                moderation_status: p.moderation_status,
                key: p.key,
                bucket: p.bucket,
            })
            .collect();
        Ok((text, photos))
    }
}

/// The conversation reads of the chats provider.
pub struct SafetyChats {
    chats: Arc<oxb_mod_chats::ChatsProvider>,
}

impl SafetyChats {
    pub fn new(deps: &Deps) -> Self {
        Self {
            chats: oxb_mod_chats::provider(deps),
        }
    }
}

#[async_trait]
impl Conversations for SafetyChats {
    async fn shared(&self, cid: &str, a: &str, b: &str) -> Result<bool, AppError> {
        self.chats.shared(cid, a, b).await
    }

    async fn of_pair(&self, a: &str, b: &str) -> Result<Option<String>, AppError> {
        self.chats.of_pair(a, b).await
    }

    async fn last(&self, cid: &str, limit: i64) -> Result<(Vec<ChatMessage>, bool), AppError> {
        let (rows, more) = self.chats.last_messages(cid, limit).await?;
        Ok((
            rows.into_iter()
                .map(|m| ChatMessage {
                    id: m.id,
                    sender_id: m.sender_id,
                    kind: m.kind,
                    text: m.text,
                    created_at: m.created_at,
                    photo_status: m.photo_status,
                    photo_key: m.photo_key,
                    photo_bucket: m.photo_bucket,
                    unsent_at: m.unsent_at,
                })
                .collect(),
            more,
        ))
    }
}

/// The object store, for evidence copies.
pub struct SafetyObjects {
    storage: Arc<dyn ObjectStore>,
}

#[async_trait]
impl Objects for SafetyObjects {
    async fn copy(&self, src_key: &str, dst_key: &str) -> Result<(), AppError> {
        self.storage
            .copy(src_key, dst_key)
            .await
            .map_err(AppError::internal)
    }
}
