//! `oxb_mod_users` consumes the photos module: the first photo of members and the data export
//! (ENG-583).

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_photos::app::{Blocks, Files, Members, UploadRequest, UploadSlot, UploadedFile};
use oxb_mod_photos::{Consumers, PhotosModule, PhotosProvider};
use oxb_mod_users::{ExportFile, Photos, PhotosExport};

/// The photos provider as the users module's [`Photos`].
pub struct UsersPhotos {
    photos: Arc<PhotosProvider>,
}

impl UsersPhotos {
    /// Builds the provider on its own photos module. The provider's reads need none of the
    /// module's consumers (which would loop back on users), so they are inert here.
    pub fn new(deps: &Deps) -> Self {
        let module = PhotosModule::new(
            deps,
            Consumers {
                files: Arc::new(Detached),
                members: Arc::new(Detached),
                blocks: Arc::new(Detached),
            },
        );
        Self {
            photos: module.provider(),
        }
    }
}

impl UsersPhotos {
    /// The photos provider, for the other adapters that read photos with inert consumers.
    pub(crate) fn provider(&self) -> Arc<PhotosProvider> {
        self.photos.clone()
    }
}

#[async_trait]
impl Photos for UsersPhotos {
    async fn first_photo_urls(&self, ids: &[String]) -> Result<HashMap<String, String>, AppError> {
        self.photos.first_photo_urls(ids).await
    }
}

impl UsersPhotos {
    /// The photos part of the data export (ACC-141).
    pub async fn export(&self, user_id: &str) -> Result<PhotosExport, AppError> {
        let e = self.photos.export(user_id).await?;
        let photos =
            serde_json::to_value(&e.photos).map_err(|err| AppError::internal(err.to_string()))?;
        Ok(PhotosExport {
            photos,
            bodies: e
                .bodies
                .into_iter()
                .map(|b| ExportFile::body(b.name, b.body))
                .collect(),
        })
    }
}

/// A consumer the photos provider never calls.
struct Detached;

fn detached() -> AppError {
    AppError::internal("photos consumer used on a detached provider")
}

#[async_trait]
impl Files for Detached {
    async fn presign(&self, _: &str, _: UploadRequest) -> Result<UploadSlot, AppError> {
        Err(detached())
    }
    async fn confirm(&self, _: &str, _: &str) -> Result<UploadedFile, AppError> {
        Err(detached())
    }
    async fn attach(&self, _: &str, _: &str) -> Result<bool, AppError> {
        Err(detached())
    }
    async fn release(&self, _: &str) -> Result<(), AppError> {
        Err(detached())
    }
}

#[async_trait]
impl Members for Detached {
    async fn visible(&self, _: &str) -> Result<bool, AppError> {
        Err(detached())
    }
}

#[async_trait]
impl Blocks for Detached {
    async fn is_blocked(&self, _: &str, _: &str) -> Result<bool, AppError> {
        Err(detached())
    }
}
