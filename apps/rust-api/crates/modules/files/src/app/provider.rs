//! The provider other modules consume through `oxb_mod_files_port`; `oxb_app` adapts it to each
//! consumer's own trait (ENG-583).

use std::sync::Arc;
use std::time::Duration;

use oxb_kernel_core::AppError;
use oxb_mod_files_port::{FileRef, PresignRequest, UploadRef};

use super::{PresignInput, UseCases};
use crate::domain::File;

/// Attach, release, read URL, get, presign and confirm for the other modules.
pub struct FilesProvider {
    cases: Arc<UseCases>,
}

fn view(f: &File) -> FileRef {
    FileRef {
        id: f.id.clone(),
        feature_type: f.feature_type,
        status: f.status,
        storage_key: f.storage_key.clone(),
        bucket: f.bucket.clone(),
        content_type: f.content_type.clone(),
        size: f.size,
    }
}

impl FilesProvider {
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// Presigns an upload for `user_id`.
    pub async fn presign(&self, user_id: &str, r: PresignRequest) -> Result<UploadRef, AppError> {
        let p = self
            .cases
            .create_presigned_upload(
                user_id,
                PresignInput {
                    filename: r.filename,
                    folder: String::new(),
                    content_type: r.content_type,
                    file_size: r.file_size,
                    feature_type: r.feature_type,
                    is_public: false,
                    expires_in: 0,
                },
            )
            .await?;
        Ok(UploadRef {
            file: view(&p.file),
            upload_url: p.upload_url,
            headers: p.headers,
            expires_in: p.expires_in,
            expires_at: p.expires_at,
        })
    }

    /// Confirms the upload of `id` for its owner.
    pub async fn confirm(&self, id: &str, user_id: &str) -> Result<FileRef, AppError> {
        Ok(view(&self.cases.confirm_file_upload(id, user_id).await?))
    }

    /// The file when `user_id` owns it, else 404.
    pub async fn get(&self, id: &str, user_id: &str) -> Result<FileRef, AppError> {
        Ok(view(&self.cases.owned(id, user_id).await?))
    }

    /// Claims an `UPLOADED` file for its owner (`UPLOADED` to `ATTACHED`); whether it won.
    pub async fn attach(&self, id: &str, user_id: &str) -> Result<bool, AppError> {
        if !oxb_kernel_core::ids::valid(id) || !oxb_kernel_core::ids::valid(user_id) {
            return Ok(false);
        }
        Ok(self
            .cases
            .repo
            .claim(self.cases.db.conn(), id, user_id, self.cases.clock.now())
            .await?)
    }

    /// Retires an `ATTACHED` file (`ATTACHED` to `DELETED`); the cleanup removes the object.
    pub async fn release(&self, id: &str) -> Result<(), AppError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Ok(());
        }
        Ok(self
            .cases
            .repo
            .retire(self.cases.db.conn(), id, self.cases.clock.now())
            .await?)
    }

    /// The public URL of a public file, else a presigned GET; `None` for an unknown file.
    pub async fn read_url(&self, id: &str, ttl: Duration) -> Result<Option<String>, AppError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Ok(None);
        }
        let Some(f) = self.cases.repo.find_by_id(self.cases.db.conn(), id).await? else {
            return Ok(None);
        };
        let public = self.cases.public_url_of(&f);
        if !public.is_empty() {
            return Ok(Some(public));
        }
        let url = self
            .cases
            .storage
            .presign_get(&f.storage_key, ttl)
            .await
            .map_err(AppError::internal)?;
        Ok(Some(url))
    }
}
