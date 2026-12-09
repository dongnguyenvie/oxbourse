//! Raw SQL the Postgres-backed tests use to read state back (the app layer never imports sqlx,
//! ENG-582).

use oxb_kernel_db::Db;

/// Rows of `moderation_claims` of an item, live or not.
pub async fn claim_rows(db: &Db, item_id: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM moderation_claims WHERE item_id = $1::uuid")
        .bind(item_id)
        .fetch_one(db.pool())
        .await
        .unwrap()
}

/// Outbox rows of `topic` whose payload has `key` = `value`.
pub async fn outbox_rows(db: &Db, topic: &str, key: &str, value: &str) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM outbox_events WHERE topic = $1 AND payload->>$2 = $3")
        .bind(topic)
        .bind(key)
        .bind(value)
        .fetch_one(db.pool())
        .await
        .unwrap()
}
