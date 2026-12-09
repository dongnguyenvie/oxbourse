//! `oxb_mod_support` consumes the files provider for screenshots (ENG-583).

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_files::{FilesModule, FilesProvider};
use oxb_mod_support::app::Files;
use oxb_mod_support::{FileRef, PresignRequest, UploadRef};

/// The files [`FilesProvider`] as the support module's [`Files`].
pub struct SupportFiles {
    files: Arc<FilesProvider>,
}

impl SupportFiles {
    /// Builds the provider on its own files module: the constructors only wire structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            files: FilesModule::new(deps).provider(),
        }
    }
}

#[async_trait]
impl Files for SupportFiles {
    async fn presign(&self, user_id: &str, r: PresignRequest) -> Result<UploadRef, AppError> {
        self.files.presign(user_id, r).await
    }

    async fn confirm(&self, id: &str, user_id: &str) -> Result<FileRef, AppError> {
        self.files.confirm(id, user_id).await
    }

    async fn get(&self, id: &str, user_id: &str) -> Result<FileRef, AppError> {
        self.files.get(id, user_id).await
    }

    async fn attach(&self, id: &str, user_id: &str) -> Result<bool, AppError> {
        self.files.attach(id, user_id).await
    }

    async fn release(&self, id: &str) -> Result<(), AppError> {
        self.files.release(id).await
    }

    async fn read_url(&self, id: &str, ttl: Duration) -> Result<Option<String>, AppError> {
        self.files.read_url(id, ttl).await
    }
}
