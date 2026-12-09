//! `oxb_mod_photos` consumes the files module (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_files::{FilesModule, FilesProvider, PresignRequest};
use oxb_mod_photos::app::{Files, UploadRequest, UploadSlot, UploadedFile};

/// The files [`FilesProvider`] as the photos module's [`Files`].
pub struct PhotosFiles {
    files: Arc<FilesProvider>,
}

impl PhotosFiles {
    /// Builds the provider on its own files module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            files: FilesModule::new(deps).provider(),
        }
    }
}

#[async_trait]
impl Files for PhotosFiles {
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
}
