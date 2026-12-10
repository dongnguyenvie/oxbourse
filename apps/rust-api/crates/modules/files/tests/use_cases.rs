//! The use cases of the module on Postgres (`TEST_DATABASE_URL`, skipped when it is not set),
//! with the fakes of `harness` (ENG-440, ENG-442).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod harness;

mod cleanup_orphans_job {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use oxb_mod_files::app::PresignInput;

    #[tokio::test]
    async fn run_cleanup_orphans_idempotent() {
        let Some(h) = Harness::with_db().await else {
            return;
        };
        let u = h.owner().await;
        let mk = |size| PresignInput {
            filename: "a.png".into(),
            folder: String::new(),
            content_type: "image/png".into(),
            file_size: size,
            feature_type: FileFeatureType::ProfilePhoto,
            is_public: false,
            expires_in: 0,
        };
        let orphan = h
            .cases
            .create_presigned_upload(&u, mk(4))
            .await
            .unwrap()
            .file;
        let claimed = h
            .cases
            .create_presigned_upload(&u, mk(4))
            .await
            .unwrap()
            .file;
        for f in [&orphan, &claimed] {
            h.storage.upload(&f.storage_key, vec![0; 4], "image/png");
        }
        h.cases.confirm_file_upload(&claimed.id, &u).await.unwrap();

        // nothing is old enough yet
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(h.storage.contains(&orphan.storage_key));

        // past the 24 h age the unattached one goes, the row and the object
        h.clock.advance(std::time::Duration::from_secs(25 * 3600));
        assert!(
            h.repo_claim(&claimed.id, &u).await,
            "the owner claims it meanwhile"
        );
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(!h.storage.contains(&orphan.storage_key));
        assert!(h.repo_find(&orphan.id).await.is_none());

        // the claimed one is left alone, row and object
        assert!(h.storage.contains(&claimed.storage_key));
        assert_eq!(
            h.repo_find(&claimed.id).await.unwrap().status,
            FileStatus::Attached
        );

        // a second run changes nothing
        h.cases.run_cleanup_orphans().await.unwrap();
        assert!(h.storage.contains(&claimed.storage_key));
        assert!(h.repo_find(&orphan.id).await.is_none());
        h.done().await;
    }
}

mod confirm_file_upload {
    use crate::harness::Harness;

    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use oxb_mod_files::app::PresignInput;

    async fn presigned(h: &Harness, u: &str) -> oxb_mod_files::domain::File {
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
        let Some(h) = Harness::with_db().await else {
            return;
        };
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
        h.done().await;
    }
}

mod create_presigned_upload {
    use crate::harness::Harness;

    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{FileFeatureType, FileStatus};

    use oxb_mod_files::app::PresignInput;

    use oxb_mod_files::domain::file::{IMAGE_MAX_BYTES, SUPPORT_SCREENSHOT_MAX_BYTES};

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
        let Some(h) = Harness::with_db().await else {
            return;
        };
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
        h.done().await;
    }

    #[tokio::test]
    async fn presigns_are_limited_per_member_per_hour() {
        let Some(h) = Harness::with_db().await else {
            return;
        };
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
        for _ in 0..oxb_mod_files::domain::file::UPLOADS_PER_HOUR {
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
        h.done().await;
    }
}
