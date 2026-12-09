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

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use super::PresignInput;
    use crate::app::testing::Harness;
    use crate::domain::file::{IMAGE_MAX_BYTES, SUPPORT_SCREENSHOT_MAX_BYTES};

    fn input(feature: FileFeatureType, content_type: &str, size: i64) -> PresignInput {
        PresignInput {
            filename: "My Image.JPG".into(),
            folder: String::new(),
            content_type: content_type.into(),
            file_size: size,
            feature_type: feature,
            is_public: true,
            expires_in: 0,
        }
    }

    #[tokio::test]
    async fn create_presigned_upload_rules() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.owner().await;
        let c = &h.cases;
        let invalid = |e: oxb_kernel_core::AppError| {
            assert_eq!((e.status(), e.code()), (400, codes::FILE_INVALID));
        };

        // content types and sizes
        invalid(
            c.create_presigned_upload(&u, input(FileFeatureType::ProfilePhoto, "text/plain", 10))
                .await
                .unwrap_err(),
        );
        invalid(
            c.create_presigned_upload(&u, input(FileFeatureType::ProfilePhoto, "image/png", 0))
                .await
                .unwrap_err(),
        );
        // caps by feature: 10 MiB for images, 5 MiB for a support screenshot
        c.create_presigned_upload(
            &u,
            input(FileFeatureType::ProfilePhoto, "image/png", IMAGE_MAX_BYTES),
        )
        .await
        .unwrap();
        invalid(
            c.create_presigned_upload(
                &u,
                input(
                    FileFeatureType::ProfilePhoto,
                    "image/png",
                    IMAGE_MAX_BYTES + 1,
                ),
            )
            .await
            .unwrap_err(),
        );
        c.create_presigned_upload(
            &u,
            input(
                FileFeatureType::SupportScreenshot,
                "image/png",
                SUPPORT_SCREENSHOT_MAX_BYTES,
            ),
        )
        .await
        .unwrap();
        invalid(
            c.create_presigned_upload(
                &u,
                input(
                    FileFeatureType::SupportScreenshot,
                    "image/png",
                    SUPPORT_SCREENSHOT_MAX_BYTES + 1,
                ),
            )
            .await
            .unwrap_err(),
        );

        // key layout, PENDING row, public only for profile photos, ttl
        let mut i = input(FileFeatureType::ProfilePhoto, "image/jpeg", 1000);
        i.folder = "avatars".into();
        let p = c.create_presigned_upload(&u, i).await.unwrap();
        assert_eq!(p.file.status, FileStatus::Pending);
        assert!(p.file.is_public, "a profile photo may be public");
        assert_eq!(
            p.file.storage_key,
            format!("files/{u}/profile_photo/avatars/{}.JPG", p.file.id)
        );
        assert_eq!(p.method, "PUT");
        assert_eq!(p.expires_in, 600, "the configured ttl");
        assert!(p.upload_url.contains(&p.file.storage_key));
        let stored = h.cases.owned(&p.file.id, &u).await.unwrap();
        assert_eq!(stored.size, 1000);
        assert_eq!(stored.folder.as_deref(), Some("avatars"));

        let shot = c
            .create_presigned_upload(
                &u,
                input(FileFeatureType::SupportScreenshot, "image/jpeg", 1000),
            )
            .await
            .unwrap();
        assert!(!shot.file.is_public, "only profile photos can be public");
        let mut i = input(FileFeatureType::ProfilePhoto, "image/jpeg", 1000);
        i.expires_in = 60;
        assert_eq!(
            c.create_presigned_upload(&u, i).await.unwrap().expires_in,
            60,
            "a request ttl overrides the default"
        );
    }

    #[tokio::test]
    async fn presigns_are_limited_per_member_per_hour() {
        let Some(h) = Harness::with_db() else { return };
        let (me, other) = (h.owner().await, h.owner().await);
        let c = &h.cases;
        // the window is the wall-clock hour: a run across its edge proves nothing
        let hour = || {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs()
                / 3600
        };
        let start = hour();
        // a refused input does not count
        c.create_presigned_upload(&me, input(FileFeatureType::ProfilePhoto, "text/plain", 10))
            .await
            .unwrap_err();
        for _ in 0..crate::domain::file::UPLOADS_PER_HOUR {
            c.create_presigned_upload(&me, input(FileFeatureType::ProfilePhoto, "image/png", 10))
                .await
                .unwrap();
        }
        // every feature shares the count
        let refused = c
            .create_presigned_upload(&me, input(FileFeatureType::ProfilePhoto, "image/png", 10))
            .await;
        if hour() != start {
            return;
        }
        let e = refused.unwrap_err();
        assert_eq!((e.status(), e.code()), (429, codes::RATE_LIMITED));
        let wait = e.extra()["retryAfterSeconds"].as_i64().unwrap();
        assert!((1..=3600).contains(&wait), "{wait}");
        // another member has their own count
        c.create_presigned_upload(
            &other,
            input(FileFeatureType::ProfilePhoto, "image/png", 10),
        )
        .await
        .unwrap();
    }
}
