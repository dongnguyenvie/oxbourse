//! `PgStore` (app settings, legal documents) on `TEST_DATABASE_URL`; skipped when it is not set
//! (ENG-440).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use oxb_kernel_core::enums::{LegalDocumentType, Locale};
use oxb_mod_appconfig::app::Repository;
use oxb_mod_appconfig::infra::PgStore;

#[tokio::test]
async fn config_row_created_once() {
    let Some(db) = oxb_kernel_testkit::db() else {
        return;
    };
    // Everything runs in one transaction that is rolled back: the shared database is untouched.
    let mut tx = db.begin().await.unwrap();
    sqlx::query("DELETE FROM app_configs WHERE id = 'default'")
        .execute(tx.executor())
        .await
        .unwrap();
    let first = PgStore.get_or_create_config(tx.conn()).await.unwrap();
    assert!(!first.maintenance_enabled);
    assert!(first.min_version_ios.is_none() && first.maintenance_ends_at.is_none());
    let second = PgStore.get_or_create_config(tx.conn()).await.unwrap();
    assert_eq!(first, second, "the second call reads the same row");
    let (rows,): (i64,) = sqlx::query_as("SELECT count(*) FROM app_configs")
        .fetch_one(tx.executor())
        .await
        .unwrap();
    assert_eq!(rows, 1);
    tx.rollback().await.unwrap();
}

#[tokio::test]
async fn latest_legal_newest() {
    let Some(db) = oxb_kernel_testkit::db() else {
        return;
    };
    let mut tx = db.begin().await.unwrap();
    for (version, at) in [
        ("t-old", "2001-01-01"),
        ("t-new", "2099-01-01"),
        ("t-mid", "2050-01-01"),
    ] {
        sqlx::query(
            "INSERT INTO legal_documents (id, type, locale, version, content, published_at) \
             VALUES (gen_random_uuid(), 'TERMS', 'vi', $1, 'c', $2::timestamptz)",
        )
        .bind(version)
        .bind(at)
        .execute(tx.executor())
        .await
        .unwrap();
    }
    let d = PgStore
        .latest_legal(tx.conn(), LegalDocumentType::Terms, Locale::Vi)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(d.version, "t-new");
    assert_eq!(d.locale, Locale::Vi);
    // Another type of the same locale is not mixed in.
    let other = PgStore
        .latest_legal(tx.conn(), LegalDocumentType::Privacy, Locale::Vi)
        .await
        .unwrap();
    assert!(other.is_none_or(|d| d.doc_type == LegalDocumentType::Privacy));
    tx.rollback().await.unwrap();
}
