use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileFeatureType;
use oxb_mod_files_port::FileRef;

use super::UseCases;
use crate::domain::invalid_attachment;

impl UseCases {
    /// APP-20b step 3: confirms the member's own `SUPPORT_SCREENSHOT` upload; any other file is
    /// `INVALID_ATTACHMENT`.
    pub async fn confirm_support_screenshot_upload(
        &self,
        user_id: &str,
        file_id: &str,
    ) -> Result<FileRef, AppError> {
        let f = self.files.get(file_id, user_id).await?;
        if f.feature_type != FileFeatureType::SupportScreenshot {
            return Err(invalid_attachment());
        }
        self.files.confirm(file_id, user_id).await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::FileFeatureType;

    use crate::app::testing::Harness;

    #[tokio::test]
    async fn confirm_support_screenshot_upload_rules() {
        let h = Harness::new();
        let wrong = h.files.add(FileFeatureType::ProfilePhoto);
        let e = h
            .cases
            .confirm_support_screenshot_upload("u", &wrong)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::INVALID_ATTACHMENT));
        assert!(
            h.files.confirmed.lock().unwrap().is_empty(),
            "another feature is never confirmed"
        );

        let shot = h.files.add(FileFeatureType::SupportScreenshot);
        let f = h
            .cases
            .confirm_support_screenshot_upload("u", &shot)
            .await
            .unwrap();
        assert_eq!(f.id, shot);
        assert_eq!(*h.files.confirmed.lock().unwrap(), vec![shot]);

        // an unknown file is the files module's 404
        assert_eq!(
            h.cases
                .confirm_support_screenshot_upload("u", "missing")
                .await
                .unwrap_err()
                .status(),
            404
        );
    }
}
