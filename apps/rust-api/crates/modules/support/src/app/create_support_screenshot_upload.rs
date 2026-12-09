use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileFeatureType;
use oxb_mod_files_port::{PresignRequest, UploadRef};

use super::UseCases;

/// What `createSupportScreenshotUpload` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScreenshotUploadInput {
    pub filename: String,
    pub content_type: String,
    pub file_size: i64,
}

impl UseCases {
    /// APP-20b step 1: a private presigned PUT; the feature is always `SUPPORT_SCREENSHOT`.
    pub async fn create_support_screenshot_upload(
        &self,
        user_id: &str,
        input: ScreenshotUploadInput,
    ) -> Result<UploadRef, AppError> {
        self.files
            .presign(
                user_id,
                PresignRequest {
                    filename: input.filename,
                    content_type: input.content_type,
                    file_size: input.file_size,
                    feature_type: FileFeatureType::SupportScreenshot,
                },
            )
            .await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::FileFeatureType;

    use super::ScreenshotUploadInput;
    use crate::app::testing::Harness;

    #[tokio::test]
    async fn create_support_screenshot_upload_rules() {
        let h = Harness::new();
        let up = h
            .cases
            .create_support_screenshot_upload(
                "member-1",
                ScreenshotUploadInput {
                    filename: "s.png".into(),
                    content_type: "image/png".into(),
                    file_size: 123,
                },
            )
            .await
            .unwrap();
        assert_eq!(up.file.feature_type, FileFeatureType::SupportScreenshot);
        let sent = h.files.presigned.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "member-1");
        assert_eq!(sent[0].1.feature_type, FileFeatureType::SupportScreenshot);
        assert_eq!(
            (sent[0].1.filename.as_str(), sent[0].1.file_size),
            ("s.png", 123)
        );
    }
}
