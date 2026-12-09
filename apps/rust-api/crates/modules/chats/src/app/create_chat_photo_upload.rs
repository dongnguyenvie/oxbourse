use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileFeatureType;

use super::{UploadRequest, UseCases};
use crate::domain::errors::photo_unsupported;
use crate::domain::{PHOTO_MAX_BYTES, PHOTO_UPLOAD_NAME, extension_of};

/// What `createChatPhotoUpload` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateChatPhotoUploadInput {
    pub content_type: String,
    pub size_bytes: i64,
}

/// A presigned PUT for a chat photo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatUploadSlot {
    pub upload_id: String,
    pub upload_url: String,
    pub expires_at: DateTime<Utc>,
}

impl UseCases {
    /// CHA-7 step 1: a presigned PUT for a private chat photo.
    pub async fn create_chat_photo_upload(
        &self,
        user_id: &str,
        input: CreateChatPhotoUploadInput,
    ) -> Result<ChatUploadSlot, AppError> {
        let ext = extension_of(&input.content_type).ok_or_else(photo_unsupported)?;
        if input.size_bytes < 1 || input.size_bytes > PHOTO_MAX_BYTES {
            return Err(photo_unsupported());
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
                    feature_type: FileFeatureType::ChatPhoto,
                },
            )
            .await?;
        Ok(ChatUploadSlot {
            upload_id: slot.file_id,
            upload_url: slot.url,
            expires_at: slot.expires_at,
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::app::CreateChatPhotoUploadInput;
    use crate::app::testing::Harness;
    use oxb_kernel_core::enums::FileFeatureType;

    fn input(content_type: &str, size_bytes: i64) -> CreateChatPhotoUploadInput {
        CreateChatPhotoUploadInput {
            content_type: content_type.into(),
            size_bytes,
        }
    }

    #[tokio::test]
    async fn create_chat_photo_upload_rules() {
        let h = Harness::new();
        let u = h.user();
        let max = 10 * 1024 * 1024;
        for (ct, size) in [
            ("image/gif", 10),
            ("text/plain", 10),
            ("image/jpeg", 0),
            ("image/jpeg", -1),
            ("image/jpeg", max + 1),
        ] {
            let e = h
                .cases
                .create_chat_photo_upload(&u, input(ct, size))
                .await
                .unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, "PHOTO_UNSUPPORTED"),
                "{ct} {size}"
            );
        }
        assert!(h.files.presigned.lock().unwrap().is_empty());
        for size in [1, max] {
            let slot = h
                .cases
                .create_chat_photo_upload(&u, input("image/png", size))
                .await
                .unwrap();
            assert_eq!(slot.upload_url, "https://upload.test/put");
        }
        let (who, req) = h.files.presigned.lock().unwrap()[0].clone();
        assert_eq!(who, u);
        assert_eq!(
            (req.filename.as_str(), req.feature_type),
            ("chat.png", FileFeatureType::ChatPhoto)
        );
    }
}
