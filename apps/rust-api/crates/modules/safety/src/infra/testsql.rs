//! Raw SQL the Postgres-backed tests use to read state back (the app layer never imports sqlx,
//! ENG-582).

use oxb_kernel_db::Db;

/// Rows of `sql`, a `count(*)` with two text binds.
pub async fn count2(db: &Db, sql: &str, a: &str, b: &str) -> i64 {
    sqlx::query_scalar::<_, i64>(sql)
        .bind(a)
        .bind(b)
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
