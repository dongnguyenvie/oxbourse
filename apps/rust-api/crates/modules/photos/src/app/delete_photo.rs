use oxb_kernel_core::AppError;

use super::{UseCases, photo_lock};
use crate::domain::errors::not_found;

/// What `deletePhoto` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeletePhoto {
    pub ok: bool,
}

impl UseCases {
    /// Soft-deletes one of the member's photos, closes the position gap and releases the file
    /// (PHO-7). A failed release is logged: the cleanup job retires the file later.
    pub async fn delete_photo(
        &self,
        user_id: &str,
        photo_id: &str,
    ) -> Result<DeletePhoto, AppError> {
        let mut tx = self.db.begin().await?;
        let file_id = match self.delete_in(&mut tx, user_id, photo_id).await {
            Ok(file_id) => file_id,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(err);
            }
        };
        tx.commit().await?;
        if let Err(err) = self.consumers.files.release(&file_id).await {
            tracing::warn!(file_id = %file_id, error = %err, "photos: release file failed");
        }
        Ok(DeletePhoto { ok: true })
    }

    async fn delete_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
        photo_id: &str,
    ) -> Result<String, AppError> {
        self.repo.lock(tx.conn(), &photo_lock(user_id)).await?;
        let photo = if oxb_kernel_core::ids::valid(photo_id) {
            self.repo.live_photo(tx.conn(), user_id, photo_id).await?
        } else {
            None
        };
        let Some(photo) = photo else {
            return Err(not_found());
        };
        self.repo
            .soft_delete_photo(tx.conn(), &photo.id, self.clock.now())
            .await?;
        self.compact_positions(tx, user_id).await?;
        Ok(photo.file_id)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::FileFeatureType;

    use crate::app::ConfirmPhotoUploadInput;
    use crate::app::testing::{Harness, new_id};

    /// Soft delete, compaction and the file release, on Postgres.
    #[tokio::test]
    async fn delete_photo_rules() {
        let Some(h) = Harness::pg() else { return };
        let (me, other) = (new_id(), new_id());
        let mut photos = Vec::new();
        let mut files = Vec::new();
        for _ in 0..3 {
            let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
            files.push(f.clone());
            photos.push(
                h.cases
                    .confirm_photo_upload(
                        &me,
                        ConfirmPhotoUploadInput {
                            upload_id: f,
                            width: 640,
                            height: 480,
                            position: None,
                        },
                    )
                    .await
                    .unwrap(),
            );
        }
        // another member's photo, an unknown id and a malformed one are NOT_FOUND
        for id in [photos[0].id.clone(), new_id(), "nope".to_owned()] {
            let e = h.cases.delete_photo(&other, &id).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (404, "NOT_FOUND"), "{id}");
        }
        assert!(h.files.released.lock().unwrap().is_empty());

        assert!(h.cases.delete_photo(&me, &photos[0].id).await.unwrap().ok);
        let left = h.cases.my_photos(&me).await.unwrap();
        assert_eq!(
            left.iter()
                .map(|p| (p.id.clone(), p.position))
                .collect::<Vec<_>>(),
            vec![(photos[1].id.clone(), 0), (photos[2].id.clone(), 1)]
        );
        assert_eq!(*h.files.released.lock().unwrap(), vec![files[0].clone()]);
        // gone for good: a second delete is NOT_FOUND
        let e = h.cases.delete_photo(&me, &photos[0].id).await.unwrap_err();
        assert_eq!(e.status(), 404);
    }
}
