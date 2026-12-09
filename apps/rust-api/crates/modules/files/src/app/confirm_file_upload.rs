use oxb_infra_storage::StorageError;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileStatus;

use super::{UseCases, is_confirmed};
use crate::domain::File;
use crate::domain::errors::{file_mismatch, file_unavailable};

/// What `confirmFileUpload` returns: the file, now `UPLOADED` (or already confirmed).
pub type ConfirmFileUpload = File;

impl UseCases {
    /// Checks the object (HEAD) against the row and moves `PENDING` to `UPLOADED` (ENG-342).
    pub async fn confirm_file_upload(
        &self,
        id: &str,
        user_id: &str,
    ) -> Result<ConfirmFileUpload, AppError> {
        let f = self.owned(id, user_id).await?;
        if is_confirmed(f.status) {
            return Ok(f);
        }
        if f.status != FileStatus::Pending {
            return Err(file_unavailable());
        }
        let info = match self.storage.head(&f.storage_key).await {
            Ok(info) => info,
            Err(StorageError::NotFound) => return Err(file_mismatch()),
            Err(e) => return Err(AppError::internal(e)),
        };
        if info.size as i64 != f.size || info.content_type != f.content_type {
            return Err(file_mismatch());
        }
        let won = self
            .repo
            .mark_uploaded(self.db.conn(), id, user_id, &info.etag, self.clock.now())
            .await?;
        let cur = self.owned(id, user_id).await?;
        if !won && !is_confirmed(cur.status) {
            return Err(file_unavailable());
        }
        Ok(cur)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use crate::app::PresignInput;
    use crate::app::testing::Harness;

    async fn presigned(h: &Harness, u: &str) -> crate::domain::File {
        h.cases
            .create_presigned_upload(
                u,
                PresignInput {
                    filename: "a.png".into(),
                    folder: String::new(),
                    content_type: "image/png".into(),
                    file_size: 4,
                    feature_type: FileFeatureType::ProfilePhoto,
                    is_public: false,
                    expires_in: 0,
                },
            )
            .await
            .unwrap()
            .file
    }

    #[tokio::test]
    async fn confirm_file_upload_rules() {
        let Some(h) = Harness::with_db() else { return };
        let u = h.owner().await;
        let other = h.owner().await;

        // the object is not there yet
        let f = presigned(&h, &u).await;
        let e = h.cases.confirm_file_upload(&f.id, &u).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::FILE_MISMATCH));

        // another owner sees a 404, an unknown or malformed id too
        assert_eq!(
            h.cases
                .confirm_file_upload(&f.id, &other)
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_eq!(
            h.cases
                .confirm_file_upload("nope", &u)
                .await
                .unwrap_err()
                .status(),
            404
        );

        // wrong size, then wrong content type
        h.storage.upload(&f.storage_key, vec![0; 5], "image/png");
        let e = h.cases.confirm_file_upload(&f.id, &u).await.unwrap_err();
        assert_eq!(e.code(), codes::FILE_MISMATCH);
        h.storage.upload(&f.storage_key, vec![0; 4], "image/jpeg");
        let e = h.cases.confirm_file_upload(&f.id, &u).await.unwrap_err();
        assert_eq!(e.code(), codes::FILE_MISMATCH);

        // the right object confirms and stores the etag; a second confirm is the same file
        h.storage.upload(&f.storage_key, vec![0; 4], "image/png");
        let done = h.cases.confirm_file_upload(&f.id, &u).await.unwrap();
        assert_eq!(done.status, FileStatus::Uploaded);
        assert_eq!(done.etag.as_deref(), Some("etag-4"));
        let again = h.cases.confirm_file_upload(&f.id, &u).await.unwrap();
        assert_eq!(
            (again.status, again.etag),
            (FileStatus::Uploaded, done.etag)
        );

        // a file already attached is also answered as confirmed
        assert!(h.repo_claim(&f.id, &u).await);
        let att = h.cases.confirm_file_upload(&f.id, &u).await.unwrap();
        assert_eq!(att.status, FileStatus::Attached);

        // a deleted file is unavailable (409)
        let g = presigned(&h, &u).await;
        h.repo_retire(&g.id).await;
        let e = h.cases.confirm_file_upload(&g.id, &u).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (409, codes::FILE_UNAVAILABLE));
    }
}
