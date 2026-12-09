//! `oxb_mod_chats` consumes the member reads of the users module and the first photos of the photos
//! module (ENG-583).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_chats::{Card, Members, Photos};
use oxb_mod_photos::PhotosProvider;
use oxb_mod_users::UsersModule;
use oxb_mod_users::app::ChatsReadsProvider;

use super::UsersPhotos;

/// The member card reads of the users provider.
pub struct ChatsUsers {
    users: Arc<ChatsReadsProvider>,
}

impl ChatsUsers {
    /// Builds the provider on its own users module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        let users = UsersModule::new(deps, crate::modules::users_consumers(deps));
        Self {
            users: users.chats_reads(),
        }
    }
}

#[async_trait]
impl Members for ChatsUsers {
    async fn chat_members(&self, ids: &[String]) -> Result<HashMap<String, Card>, AppError> {
        Ok(self
            .users
            .chat_members(ids)
            .await?
            .into_iter()
            .map(|(id, m)| {
                (
                    id,
                    Card {
                        status: m.status,
                        first_name: m.first_name,
                    },
                )
            })
            .collect())
    }
}

/// The first photo reads of the photos provider.
pub struct ChatsPhotos {
    photos: Arc<PhotosProvider>,
}

impl ChatsPhotos {
    pub fn new(deps: &Deps) -> Self {
        Self {
            photos: UsersPhotos::new(deps).provider(),
        }
    }
}

#[async_trait]
impl Photos for ChatsPhotos {
    async fn first_photo_urls(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError> {
        self.photos.first_photo_urls(ids).await
    }
}
