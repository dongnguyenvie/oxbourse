use oxb_infra_imageproc::{Format, Options};
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::FileFeatureType;

use super::{PhotoView, UseCases, photo_lock};
use crate::domain::errors::{file_unavailable, photo_invalid, photos_max};
use crate::domain::{MAX_DIMENSION_PX, ORIGINAL_QUALITY, PHOTO_MIN_SIDE_PX, PHOTOS_MAX, Photo};

/// What `confirmPhotoUpload` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfirmPhotoUploadInput {
    pub upload_id: String,
    pub width: i64,
    pub height: i64,
    pub position: Option<i64>,
}

/// What `confirmPhotoUpload` returns: the photo at its slot.
pub type ConfirmPhotoUpload = PhotoView;

/// The re-encoded original.
struct Normalized {
    data_len: i32,
    width: i32,
    height: i32,
    content_type: &'static str,
}

impl UseCases {
    /// Step 2 of an upload: confirms the file, strips and re-encodes the original, and creates the
    /// photo at its slot. Idempotent per file (PHO-3..5).
    pub async fn confirm_photo_upload(
        &self,
        user_id: &str,
        input: ConfirmPhotoUploadInput,
    ) -> Result<ConfirmPhotoUpload, AppError> {
        let min_side = i64::from(PHOTO_MIN_SIDE_PX);
        if input.width.min(input.height) < min_side {
            return Err(photo_invalid());
        }
        if let Some(existing) = self.photo_of_file(user_id, &input.upload_id).await? {
            return self.view(&existing).await;
        }

        let file = self
            .consumers
            .files
            .confirm(&input.upload_id, user_id)
            .await?;
        if file.feature_type != FileFeatureType::ProfilePhoto {
            return Err(photo_invalid());
        }
        let img = self.normalize(&file.key).await?;

        let mut tx = self.db.begin().await?;
        let photo = match self.create_in(&mut tx, user_id, &input, &file, &img).await {
            Ok(photo) => photo,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(err);
            }
        };
        tx.commit().await?;
        self.view(&photo).await
    }

    async fn photo_of_file(&self, user_id: &str, file_id: &str) -> Result<Option<Photo>, AppError> {
        if !oxb_kernel_core::ids::valid(file_id) {
            return Ok(None);
        }
        Ok(self
            .repo
            .photo_by_file(self.db.conn(), user_id, file_id)
            .await?)
    }

    /// The writes of the transaction: the lock, the count, the file claim, the shift, the row.
    async fn create_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
        input: &ConfirmPhotoUploadInput,
        file: &super::UploadedFile,
        img: &Normalized,
    ) -> Result<Photo, AppError> {
        self.repo.lock(tx.conn(), &photo_lock(user_id)).await?;
        if let Some(again) = self
            .repo
            .photo_by_file(tx.conn(), user_id, &file.id)
            .await?
        {
            return Ok(again);
        }
        let count = self.repo.count_active(tx.conn(), user_id).await?;
        if count >= PHOTOS_MAX {
            return Err(photos_max());
        }
        if !self.consumers.files.attach(&file.id, user_id).await? {
            return Err(file_unavailable());
        }
        let position = match input.position {
            Some(p) if p >= 0 && p < count => p,
            _ => count,
        };
        let now = self.clock.now();
        if position < count {
            self.repo
                .shift_positions(tx.conn(), user_id, position as i32, now)
                .await?;
        }
        let photo = Photo {
            id: oxb_kernel_core::ids::new_string(),
            user_id: user_id.to_owned(),
            file_id: file.id.clone(),
            storage_key: file.key.clone(),
            bucket: file.bucket.clone(),
            position: position as i32,
            width: img.width,
            height: img.height,
            content_type: img.content_type.to_owned(),
            size_bytes: img.data_len,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        self.repo.create_photo(tx.conn(), &photo).await?;
        Ok(photo)
    }

    /// Reads the object, refuses what is not a decodable picture of an accepted size and writes
    /// it back re-encoded, EXIF and GPS gone (PHO-4, ENG-342).
    async fn normalize(&self, key: &str) -> Result<Normalized, AppError> {
        let data = self.storage.get(key).await.map_err(AppError::internal)?;
        let images = self.images.clone();
        let processed = tokio::task::spawn_blocking(move || {
            let info = images.probe(&data).map_err(|_| photo_invalid())?;
            let format = if info.content_type == "image/webp" {
                Format::Webp
            } else {
                Format::Jpeg
            };
            images
                .process(
                    &data,
                    &Options {
                        format,
                        quality: ORIGINAL_QUALITY,
                        ..Options::default()
                    },
                )
                .map_err(|_| photo_invalid())
        })
        .await
        .map_err(AppError::internal)??;
        let (w, h) = (processed.width, processed.height);
        if w.min(h) < PHOTO_MIN_SIDE_PX || w.max(h) > MAX_DIMENSION_PX {
            return Err(photo_invalid());
        }
        let data_len = processed.data.len() as i32;
        let content_type = processed.content_type;
        self.storage
            .put(key, processed.data, content_type)
            .await
            .map_err(AppError::internal)?;
        Ok(Normalized {
            data_len,
            width: w as i32,
            height: h as i32,
            content_type,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::UploadedFile;
    use crate::app::testing::{Harness, new_id};

    fn input(upload_id: &str, w: i64, h: i64, position: Option<i64>) -> ConfirmPhotoUploadInput {
        ConfirmPhotoUploadInput {
            upload_id: upload_id.into(),
            width: w,
            height: h,
            position,
        }
    }

    #[tokio::test]
    async fn confirm_photo_upload_rules() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.visible_member();
        let code = |e: AppError| (e.status(), e.code());

        // a declared small side
        let f = h.upload(FileFeatureType::ProfilePhoto, 800, 600);
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 319, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_INVALID"));
        // another feature type
        let f = h.upload(FileFeatureType::ChatPhoto, 800, 600);
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_INVALID"));
        // an object that is no picture
        let f = new_id();
        h.storage
            .upload(&format!("uploads/{f}.jpg"), b"junk".to_vec(), "image/jpeg");
        h.files.uploads.lock().unwrap().insert(
            f.clone(),
            UploadedFile {
                id: f.clone(),
                key: format!("uploads/{f}.jpg"),
                bucket: "test-bucket".into(),
                feature_type: FileFeatureType::ProfilePhoto,
            },
        );
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_INVALID"));
        // the decoded small side
        let f = h.upload(FileFeatureType::ProfilePhoto, 100, 900);
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTO_INVALID"));
        // an unknown upload
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&new_id(), 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(e.status(), 404);
        assert!(h.positions(&me).is_empty());

        // a lost claim
        *h.files.attach_ok.lock().unwrap() = false;
        let f = h.upload(FileFeatureType::ProfilePhoto, 800, 600);
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (409, "FILE_UNAVAILABLE"));
        *h.files.attach_ok.lock().unwrap() = true;
        assert!(h.positions(&me).is_empty());

        // success, then a full gallery
        let ok = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap();
        assert_eq!((ok.position, ok.width, ok.height), (0, 800, 600));
        for i in 1..PHOTOS_MAX {
            h.photo(&me, i as i32);
        }
        let f = h.upload(FileFeatureType::ProfilePhoto, 800, 600);
        let e = h
            .cases
            .confirm_photo_upload(&me, input(&f, 800, 600, None))
            .await
            .unwrap_err();
        assert_eq!(code(e), (400, "PHOTOS_MAX"));
    }

    /// The slot, the shift and the idempotence, on Postgres (the `photos` table).
    #[tokio::test]
    async fn confirm_photo_upload_repo() {
        let Some(h) = Harness::pg() else { return };
        let me = new_id();
        let mut ids = Vec::new();
        for _ in 0..3 {
            let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
            let p = h
                .cases
                .confirm_photo_upload(&me, input(&f, 640, 480, None))
                .await
                .unwrap();
            ids.push((f, p));
        }
        assert_eq!(
            ids.iter().map(|(_, p)| p.position).collect::<Vec<_>>(),
            vec![0, 1, 2]
        );
        // insert at slot 1: the later photos shift down
        let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
        let mid = h
            .cases
            .confirm_photo_upload(&me, input(&f, 640, 480, Some(1)))
            .await
            .unwrap();
        assert_eq!(mid.position, 1);
        let order: Vec<String> = h
            .cases
            .my_photos(&me)
            .await
            .unwrap()
            .into_iter()
            .map(|p| p.id)
            .collect();
        assert_eq!(
            order,
            vec![
                ids[0].1.id.clone(),
                mid.id.clone(),
                ids[1].1.id.clone(),
                ids[2].1.id.clone()
            ]
        );
        // a slot past the end means last
        let f = h.upload(FileFeatureType::ProfilePhoto, 640, 480);
        let last = h
            .cases
            .confirm_photo_upload(&me, input(&f, 640, 480, Some(8)))
            .await
            .unwrap();
        assert_eq!(last.position, 4);
        // a second confirm of the same file is the same photo, nothing new
        let again = h
            .cases
            .confirm_photo_upload(&me, input(&f, 640, 480, Some(0)))
            .await
            .unwrap();
        assert_eq!((again.id.as_str(), again.position), (last.id.as_str(), 4));
        assert_eq!(h.cases.my_photos(&me).await.unwrap().len(), 5);
    }
}
