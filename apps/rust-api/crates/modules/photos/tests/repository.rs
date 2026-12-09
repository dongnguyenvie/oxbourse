//! The photos repository on Postgres (`TEST_DATABASE_URL`, skipped when unset), RB-7.9.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::Utc;
use oxb_kernel_core::ids;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_photos::app::Repository;
use oxb_mod_photos::domain::Photo;
use oxb_mod_photos::infra::PgPhotos;

fn photo(user: &str, position: i32) -> Photo {
    let now = Utc::now();
    Photo {
        id: ids::new_string(),
        user_id: user.into(),
        file_id: ids::new_string(),
        storage_key: format!("photos/{}", ids::new_string()),
        bucket: "b".into(),
        position,
        width: 10,
        height: 20,
        content_type: "image/jpeg".into(),
        size_bytes: 123,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    }
}

#[tokio::test]
async fn create_read_and_count() {
    let Some(db) = db() else { return };
    let r = PgPhotos;
    let u = seed_user(&db, &email("ph")).await;
    let (a, b) = (photo(&u, 0), photo(&u, 1));
    r.create_photo(db.conn(), &b).await.unwrap();
    r.create_photo(db.conn(), &a).await.unwrap();
    let live = r.active_photos(db.conn(), &u).await.unwrap();
    assert_eq!(
        live.iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        vec![a.id.clone(), b.id.clone()]
    );
    assert_eq!(r.count_active(db.conn(), &u).await.unwrap(), 2);
    let got = r
        .photo_by_file(db.conn(), &u, &a.file_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (got.id.as_str(), got.width, got.height, got.size_bytes),
        (a.id.as_str(), 10, 20, 123)
    );
    assert!(
        r.photo_by_file(db.conn(), &u, &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
    // another member's lookup does not see it
    let other = seed_user(&db, &email("ph")).await;
    assert!(
        r.live_photo(db.conn(), &other, &a.id)
            .await
            .unwrap()
            .is_none()
    );
    assert!(r.live_photo(db.conn(), &u, &a.id).await.unwrap().is_some());
}

#[tokio::test]
async fn soft_delete_hides_and_all_photos_lists_live_first() {
    let Some(db) = db() else { return };
    let r = PgPhotos;
    let u = seed_user(&db, &email("ph")).await;
    let (a, b) = (photo(&u, 0), photo(&u, 1));
    r.create_photo(db.conn(), &a).await.unwrap();
    r.create_photo(db.conn(), &b).await.unwrap();
    assert!(
        r.soft_delete_photo(db.conn(), &a.id, Utc::now())
            .await
            .unwrap()
    );
    assert!(
        !r.soft_delete_photo(db.conn(), &a.id, Utc::now())
            .await
            .unwrap()
    );
    assert_eq!(r.count_active(db.conn(), &u).await.unwrap(), 1);
    assert!(r.live_photo(db.conn(), &u, &a.id).await.unwrap().is_none());
    let all = r.all_photos(db.conn(), &u).await.unwrap();
    assert_eq!(all.len(), 2);
    assert_eq!(all[0].id, b.id, "live first");
    assert!(all[1].deleted_at.is_some());
}

#[tokio::test]
async fn shift_and_set_position_and_first_photos() {
    let Some(db) = db() else { return };
    let r = PgPhotos;
    let u = seed_user(&db, &email("ph")).await;
    let (a, b) = (photo(&u, 0), photo(&u, 1));
    r.create_photo(db.conn(), &a).await.unwrap();
    r.create_photo(db.conn(), &b).await.unwrap();
    r.shift_positions(db.conn(), &u, 0, Utc::now())
        .await
        .unwrap();
    let live = r.active_photos(db.conn(), &u).await.unwrap();
    assert_eq!(
        live.iter().map(|p| p.position).collect::<Vec<_>>(),
        vec![1, 2]
    );
    r.set_position(db.conn(), &b.id, 0, Utc::now())
        .await
        .unwrap();
    let first = r
        .first_photos(db.conn(), std::slice::from_ref(&u))
        .await
        .unwrap();
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, b.id);
    let empty = r
        .first_photos(db.conn(), &[seed_user(&db, &email("ph")).await])
        .await
        .unwrap();
    assert!(empty.is_empty());
}

#[tokio::test]
async fn unique_file_id_is_a_db_error() {
    let Some(db) = db() else { return };
    let r = PgPhotos;
    let u = seed_user(&db, &email("ph")).await;
    let a = photo(&u, 0);
    r.create_photo(db.conn(), &a).await.unwrap();
    let mut dup = photo(&u, 1);
    dup.file_id = a.file_id.clone();
    assert!(r.create_photo(db.conn(), &dup).await.is_err());
}

#[tokio::test]
async fn lock_runs_in_a_transaction() {
    let Some(db) = db() else { return };
    let mut tx = db.begin().await.unwrap();
    PgPhotos.lock(tx.conn(), &ids::new_string()).await.unwrap();
    tx.commit().await.unwrap();
}
