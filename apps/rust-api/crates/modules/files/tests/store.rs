//! `PgFiles` on a Postgres migrated by `oxb_bin_cli migrate` (RB-5.6, ENG-593): `TEST_DATABASE_URL`;
//! skipped when it is not set. Every status move is conditional.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{Duration, Utc};
use oxb_kernel_core::enums::{FileFeatureType, FileStatus};
use oxb_kernel_core::ids;
use oxb_kernel_db::Db;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_files::app::Repository;
use oxb_mod_files::domain::File;
use oxb_mod_files::infra::PgFiles;

fn file(owner: &str, status: FileStatus, age: Duration) -> File {
    let at = Utc::now() - age;
    let id = ids::new_string();
    File {
        storage_key: format!("files/{owner}/profile_photo/{id}.jpg"),
        id,
        owner_user_id: owner.to_owned(),
        bucket: "bucket".into(),
        original_name: "a.jpg".into(),
        content_type: "image/jpeg".into(),
        size: 1234,
        folder: Some("x".into()),
        feature_type: FileFeatureType::ProfilePhoto,
        is_public: true,
        status,
        etag: None,
        created_at: at,
        updated_at: at,
    }
}

async fn owner(db: &Db) -> String {
    seed_user(db, &email("files")).await
}

#[tokio::test]
async fn create_and_find() {
    let Some(db) = db() else { return };
    let (s, o) = (PgFiles, owner(&db).await);
    let f = file(&o, FileStatus::Pending, Duration::zero());
    s.create(db.conn(), &f).await.unwrap();
    let got = s.find_by_id(db.conn(), &f.id).await.unwrap().unwrap();
    assert_eq!(got.id, f.id);
    assert_eq!(got.status, FileStatus::Pending);
    assert_eq!(got.size, 1234);
    assert_eq!(got.folder.as_deref(), Some("x"));
    assert!(got.is_public && got.etag.is_none());
    assert!(s.find_owned(db.conn(), &f.id, &o).await.unwrap().is_some());
    let other = owner(&db).await;
    assert!(
        s.find_owned(db.conn(), &f.id, &other)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        s.find_by_id(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn status_moves_are_conditional() {
    let Some(db) = db() else { return };
    let (s, o, now) = (PgFiles, owner(&db).await, Utc::now());
    let other = owner(&db).await;
    let f = file(&o, FileStatus::Pending, Duration::zero());
    s.create(db.conn(), &f).await.unwrap();

    // claim needs UPLOADED
    assert!(!s.claim(db.conn(), &f.id, &o, now).await.unwrap());
    // mark_uploaded: owner only, PENDING only
    assert!(
        !s.mark_uploaded(db.conn(), &f.id, &other, "e", now)
            .await
            .unwrap()
    );
    assert!(
        s.mark_uploaded(db.conn(), &f.id, &o, "etag1", now)
            .await
            .unwrap()
    );
    assert!(
        !s.mark_uploaded(db.conn(), &f.id, &o, "etag2", now)
            .await
            .unwrap(),
        "lost race"
    );
    let got = s.find_by_id(db.conn(), &f.id).await.unwrap().unwrap();
    assert_eq!(
        (got.status, got.etag.as_deref()),
        (FileStatus::Uploaded, Some("etag1"))
    );
    // claim: owner only, UPLOADED only
    assert!(!s.claim(db.conn(), &f.id, &other, now).await.unwrap());
    assert!(s.claim(db.conn(), &f.id, &o, now).await.unwrap());
    assert!(!s.claim(db.conn(), &f.id, &o, now).await.unwrap());
    // an ATTACHED file is not deletable by the cleanup
    assert!(!s.retire_deletable(db.conn(), &f.id, now).await.unwrap());
    // retire: ATTACHED to DELETED
    s.retire(db.conn(), &f.id, now).await.unwrap();
    let got = s.find_by_id(db.conn(), &f.id).await.unwrap().unwrap();
    assert_eq!(got.status, FileStatus::Deleted);
    // retire again is a no-op; delete_retired removes the DELETED row only
    s.retire(db.conn(), &f.id, now).await.unwrap();
    s.delete_retired(db.conn(), &f.id).await.unwrap();
    assert!(s.find_by_id(db.conn(), &f.id).await.unwrap().is_none());
}

#[tokio::test]
async fn retire_deletable_and_delete_retired_guards() {
    let Some(db) = db() else { return };
    let (s, o, now) = (PgFiles, owner(&db).await, Utc::now());
    let pending = file(&o, FileStatus::Pending, Duration::zero());
    let attached = file(&o, FileStatus::Attached, Duration::zero());
    s.create(db.conn(), &pending).await.unwrap();
    s.create(db.conn(), &attached).await.unwrap();
    assert!(
        s.retire_deletable(db.conn(), &pending.id, now)
            .await
            .unwrap()
    );
    assert!(
        s.retire_deletable(db.conn(), &pending.id, now)
            .await
            .unwrap(),
        "DELETED is deletable too"
    );
    // delete_retired keeps a row that is not DELETED
    s.delete_retired(db.conn(), &attached.id).await.unwrap();
    assert!(
        s.find_by_id(db.conn(), &attached.id)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn list_orphans_by_age_status_and_limit() {
    let Some(db) = db() else { return };
    let (s, o) = (PgFiles, owner(&db).await);
    let old_pending = file(&o, FileStatus::Pending, Duration::days(3));
    let old_uploaded = file(
        &o,
        FileStatus::Uploaded,
        Duration::days(3) - Duration::hours(1),
    );
    let old_deleted = file(
        &o,
        FileStatus::Deleted,
        Duration::days(3) - Duration::hours(2),
    );
    let old_attached = file(&o, FileStatus::Attached, Duration::days(3));
    let fresh = file(&o, FileStatus::Pending, Duration::zero());
    for f in [
        &old_pending,
        &old_uploaded,
        &old_deleted,
        &old_attached,
        &fresh,
    ] {
        s.create(db.conn(), f).await.unwrap();
    }
    let cutoff = Utc::now() - Duration::days(2);
    let ours = |v: Vec<File>| -> Vec<String> {
        v.into_iter()
            .filter(|f| f.owner_user_id == o)
            .map(|f| f.id)
            .collect()
    };
    let got = ours(s.list_orphans(db.conn(), cutoff, 100_000).await.unwrap());
    assert_eq!(
        got,
        vec![old_pending.id.clone(), old_uploaded.id, old_deleted.id],
        "oldest first, no ATTACHED, nothing fresh"
    );
    let limited = s.list_orphans(db.conn(), cutoff, 1).await.unwrap();
    assert_eq!(limited.len(), 1);
}
