//! `oxb_mod_chats` consumes the files module (ENG-583).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_chats::{Files, UploadRequest, UploadSlot, UploadedFile};
use oxb_mod_files::{FilesModule, FilesProvider, PresignRequest};

/// The files [`FilesProvider`] as the chats module's [`Files`].
pub struct ChatsFiles {
    files: Arc<FilesProvider>,
}

impl ChatsFiles {
    /// Builds the provider on its own files module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            files: FilesModule::new(deps).provider(),
        }
    }
}

#[async_trait]
impl Files for ChatsFiles {
    async fn presign(&self, user_id: &str, r: UploadRequest) -> Result<UploadSlot, AppError> {
        let up = self
            .files
            .presign(
                user_id,
                PresignRequest {
                    filename: r.filename,
                    content_type: r.content_type,
                    file_size: r.size,
                    feature_type: r.feature_type,
                },
            )
            .await?;
        Ok(UploadSlot {
            file_id: up.file.id,
            url: up.upload_url,
            headers: up.headers,
            expires_at: up.expires_at,
        })
    }

    async fn confirm(&self, file_id: &str, user_id: &str) -> Result<UploadedFile, AppError> {
        let f = self.files.confirm(file_id, user_id).await?;
        Ok(UploadedFile {
            id: f.id,
            key: f.storage_key,
            bucket: f.bucket,
            feature_type: f.feature_type,
        })
    }

    async fn attach(&self, file_id: &str, user_id: &str) -> Result<bool, AppError> {
        self.files.attach(file_id, user_id).await
    }

    async fn release(&self, file_id: &str) -> Result<(), AppError> {
        self.files.release(file_id).await
    }

    async fn read_url(&self, file_id: &str, ttl: Duration) -> Option<String> {
        match self.files.read_url(file_id, ttl).await {
            Ok(url) => url,
            Err(e) => {
                tracing::warn!(error = %e, "chats: photo url not signed");
                None
            }
        }
    }
}
