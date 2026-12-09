use oxb_kernel_core::AppError;

use super::{PhotoView, UseCases};

/// What `myPhotos` returns: the signed-in member's photos in order.
pub type MyPhotos = Vec<PhotoView>;

impl UseCases {
    /// The member's live photos with signed URLs (PHO-6).
    pub async fn my_photos(&self, user_id: &str) -> Result<MyPhotos, AppError> {
        let rows = self.repo.active_photos(self.db.conn(), user_id).await?;
        self.views(&rows).await
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::FileFeatureType;

    use crate::app::ConfirmPhotoUploadInput;
    use crate::app::testing::{Harness, new_id};

    /// Live photos by position, without the deleted ones and other members' photos (Postgres).
    #[tokio::test]
    async fn my_photos_rules() {
        let Some(h) = Harness::pg() else { return };
        let (me, other) = (new_id(), new_id());
        let mut mine = Vec::new();
        for who in [&me, &me, &me, &other] {
            let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
            let p = h
                .cases
                .confirm_photo_upload(
                    who,
                    ConfirmPhotoUploadInput {
                        upload_id: f,
                        width: 640,
                        height: 480,
                        position: None,
                    },
                )
                .await
                .unwrap();
            if who == &me {
                mine.push(p.id);
            }
        }
        h.cases.delete_photo(&me, &mine[1]).await.unwrap();
        let got = h.cases.my_photos(&me).await.unwrap();
        let ids: Vec<&str> = got.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec![mine[0].as_str(), mine[2].as_str()]);
        assert_eq!(
            got.iter().map(|p| p.position).collect::<Vec<_>>(),
            vec![0, 1]
        );
        assert!(got[0].url.contains("?get"), "{}", got[0].url);
        assert!(h.cases.my_photos(&new_id()).await.unwrap().is_empty());
    }
}
