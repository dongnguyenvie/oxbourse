use std::collections::BTreeMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileFeatureType;

use super::{UploadRequest, UseCases};
use crate::domain::errors::{photo_invalid, photos_max};
use crate::domain::{PHOTO_MAX_BYTES, PHOTO_UPLOAD_NAME, PHOTOS_MAX, extension_of};

/// What `createPhotoUpload` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatePhotoUploadInput {
    pub content_type: String,
    pub size_bytes: i64,
}

/// What `createPhotoUpload` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreatePhotoUpload {
    pub upload_id: String,
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub expires_at: DateTime<Utc>,
}

impl UseCases {
    /// Step 1 of an upload: a presigned PUT for a new photo when the gallery has room (PHO-1..3).
    pub async fn create_photo_upload(
        &self,
        user_id: &str,
        input: CreatePhotoUploadInput,
    ) -> Result<CreatePhotoUpload, AppError> {
        let ext = extension_of(&input.content_type);
        let (Some(ext), true) = (ext, (1..=PHOTO_MAX_BYTES).contains(&input.size_bytes)) else {
            return Err(photo_invalid());
        };
        if self.repo.count_active(self.db.conn(), user_id).await? >= PHOTOS_MAX {
            return Err(photos_max());
        }
        let slot = self
            .consumers
            .files
            .presign(
                user_id,
                UploadRequest {
                    filename: format!("{PHOTO_UPLOAD_NAME}.{ext}"),
                    content_type: input.content_type,
                    size: input.size_bytes,
                    feature_type: FileFeatureType::ProfilePhoto,
                },
            )
            .await?;
        Ok(CreatePhotoUpload {
            upload_id: slot.file_id,
            url: slot.url,
            headers: slot.headers,
            expires_at: slot.expires_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::Harness;

    fn input(content_type: &str, size_bytes: i64) -> CreatePhotoUploadInput {
        CreatePhotoUploadInput {
            content_type: content_type.into(),
            size_bytes,
        }
    }

    #[tokio::test]
    async fn create_photo_upload_rules() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.visible_member();
        let code = |e: AppError| (e.status(), e.code());
        for (ct, size) in [
            ("image/gif", 1000),
            ("image/jpeg", 0),
            ("image/jpeg", PHOTO_MAX_BYTES + 1),
        ] {
            let e = h
                .cases
                .create_photo_upload(&me, input(ct, size))
                .await
                .unwrap_err();
            assert_eq!(code(e), (400, "PHOTO_INVALID"), "{ct} {size}");
        }
        assert!(h.files.presigned.lock().unwrap().is_empty());

        let out = h
            .cases
            .create_photo_upload(&me, input("image/png", PHOTO_MAX_BYTES))
            .await
            .unwrap();
        assert_eq!(out.url, "https://upload.test/put");
        let seen = h.files.presigned.lock().unwrap().clone();
        assert_eq!(seen.len(), 1);
        assert_eq!(seen[0].0, me);
        assert_eq!(seen[0].1.filename, "photo.png");
        assert_eq!(seen[0].1.feature_type, FileFeatureType::ProfilePhoto);

        for i in 0..PHOTOS_MAX {
            h.photo(&me, i as i32);
        }
        let e = h
            .cases
            .create_photo_upload(&me, input("image/jpeg", 1000))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTOS_MAX"));
        // a deleted photo frees a slot
        h.repo.photos.lock().unwrap()[0].deleted_at = Some(*h.clock.0.lock().unwrap());
        h.cases
            .create_photo_upload(&me, input("image/jpeg", 1000))
            .await
            .unwrap();
    }
}
