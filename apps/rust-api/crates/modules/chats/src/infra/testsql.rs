//! Raw SQL the Postgres-backed tests use to arrange state (the app layer never imports sqlx,
//! ENG-582).

use chrono::{DateTime, Utc};
use oxb_kernel_db::Db;

pub async fn close_now(db: &Db, id: &str) {
    sqlx::query("UPDATE conversations SET closed_at = now() WHERE id = $1::uuid")
        .bind(id)
        .execute(db.pool())
        .await
        .unwrap();
}

pub async fn set_closed_at(db: &Db, id: &str, at: DateTime<Utc>) {
    sqlx::query("UPDATE conversations SET closed_at = $2 WHERE id = $1::uuid")
        .bind(id)
        .bind(at)
        .execute(db.pool())
        .await
        .unwrap();
}

pub async fn set_unsent_at(db: &Db, id: &str, at: DateTime<Utc>) {
    sqlx::query("UPDATE messages SET unsent_at = $2 WHERE id = $1::uuid")
        .bind(id)
        .bind(at)
        .execute(db.pool())
        .await
        .unwrap();
}

/// Marks a message `unsent_at` or `deleted_at` now.
pub async fn stamp_message(db: &Db, col: &str, id: &str) {
    sqlx::query(&format!(
        "UPDATE messages SET {col} = now() WHERE id = $1::uuid"
    ))
    .bind(id)
    .execute(db.pool())
    .await
    .unwrap();
}

pub async fn closed_before(db: &Db, cutoff: DateTime<Utc>) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM conversations WHERE closed_at < $1")
        .bind(cutoff)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

pub async fn exists(db: &Db, table: &str, id: &str) -> bool {
    sqlx::query_scalar(&format!(
        "SELECT count(*) > 0 FROM {table} WHERE id = $1::uuid"
    ))
    .bind(id)
    .fetch_one(db.pool())
    .await
    .unwrap()
}

/// 502 old closed conversations.
pub async fn insert_old_closed(db: &Db, past: DateTime<Utc>) {
    sqlx::query(
        "INSERT INTO conversations (id, user_low_id, user_high_id, created_at, closed_at) \
         SELECT gen_random_uuid(), '00000000-0000-7000-8000-000000000000', gen_random_uuid(), $1, $1 \
         FROM generate_series(1, 502)",
    )
    .bind(past)
    .execute(db.pool())
    .await
    .unwrap();
}

pub async fn outbox_rows(db: &Db, topic: &str, key: &str, value: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM outbox_events WHERE topic = $1 AND payload->>$2 = $3")
        .bind(topic)
        .bind(key)
        .bind(value)
        .fetch_one(db.pool())
        .await
        .unwrap()
}
