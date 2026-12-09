use std::collections::BTreeMap;
use std::time::Duration;

use chrono::{DateTime, Utc};
use oxb_infra_ratelimit::Rule;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

use super::UseCases;
use crate::domain::File;
use crate::domain::errors::{file_invalid, rate_limited};
use crate::domain::file::{
    DEFAULT_TTL_SECS, IMAGE_TYPES, UPLOAD_MAX_BYTES, UPLOADS_PER_HOUR, can_be_public,
    is_accepted_type, key_folder, max_bytes, safe_ext,
};

const HOUR: Duration = Duration::from_secs(60 * 60);

/// What `createPresignedUpload` takes.
#[derive(Debug, Clone)]
pub struct PresignInput {
    pub filename: String,
    pub folder: String,
    pub content_type: String,
    pub file_size: i64,
    pub feature_type: FileFeatureType,
    pub is_public: bool,
    /// Seconds; 0 when the request gave none.
    pub expires_in: i64,
}

/// What `createPresignedUpload` returns.
#[derive(Debug, Clone)]
pub struct Presigned {
    pub file: File,
    pub upload_url: String,
    pub method: String,
    pub headers: BTreeMap<String, String>,
    pub expires_in: i64,
    pub expires_at: DateTime<Utc>,
}

impl UseCases {
    /// Presigns a direct upload and records the `PENDING` row (ENG-342), at most
    /// [`UPLOADS_PER_HOUR`] per member across every feature (ENG-603).
    pub async fn create_presigned_upload(
        &self,
        user_id: &str,
        input: PresignInput,
    ) -> Result<Presigned, AppError> {
        if !is_accepted_type(&input.content_type)
            || input.file_size < 1
            || input.file_size > UPLOAD_MAX_BYTES
        {
            return Err(file_invalid());
        }
        let feature = input.feature_type;
        if input.file_size > max_bytes(feature) {
            return Err(file_invalid());
        }
        if !IMAGE_TYPES.contains(&input.content_type.as_str()) {
            return Err(file_invalid());
        }
        self.consume_upload(user_id).await?;
        let is_public = input.is_public && can_be_public(feature);

        let mut ttl = if self.presign_ttl.is_zero() {
            Duration::from_secs(DEFAULT_TTL_SECS as u64)
        } else {
            self.presign_ttl
        };
        if input.expires_in > 0 {
            ttl = Duration::from_secs(input.expires_in as u64);
        }
        let id = oxb_kernel_core::ids::new_string();
        let key = format!(
            "{}/{id}{}",
            key_folder(user_id, feature, &input.folder),
            safe_ext(&input.filename)
        );
        let put = self
            .storage
            .presign_put(&key, &input.content_type, input.file_size as u64, ttl)
            .await
            .map_err(AppError::internal)?;
        let now = self.clock.now();
        let file = File {
            id,
            owner_user_id: user_id.to_string(),
            storage_key: key,
            bucket: self.storage.bucket().to_string(),
            original_name: input.filename,
            content_type: input.content_type,
            size: input.file_size,
            folder: (!input.folder.is_empty()).then_some(input.folder),
            feature_type: feature,
            is_public,
            status: FileStatus::Pending,
            etag: None,
            created_at: now,
            updated_at: now,
        };
        self.repo.create(self.db.conn(), &file).await?;
        Ok(Presigned {
            file,
            upload_url: put.url,
            method: put.method,
            headers: put.headers,
            expires_in: ttl.as_secs() as i64,
            expires_at: put.expires_at,
        })
    }
}

impl UseCases {
    /// Counts one presign of `user_id`; a limiter error lets it through (fail open).
    async fn consume_upload(&self, user_id: &str) -> Result<(), AppError> {
        let rule = Rule {
            limit: UPLOADS_PER_HOUR,
            window: HOUR,
        };
        match self
            .limiter
            .allow(&format!("files:rl:presign:{user_id}"), rule)
            .await
        {
            Ok(o) if !o.allowed => Err(rate_limited(o.retry_after)),
            Ok(_) => Ok(()),
            Err(e) => {
                tracing::warn!(error = %e, "files: presign rate limit skipped");
                Ok(())
            }
        }
    }
}
