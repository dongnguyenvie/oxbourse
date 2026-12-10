//! The migrated template database every isolated database is cloned from (ENG-610): running the
//! migrations takes far longer than `CREATE DATABASE … TEMPLATE`.
//!
//! The template is named `<base>_tpl_<UTC day>_<fingerprint of the migrations>` after
//! `TEST_DATABASE_URL`'s database, so a changed migration set builds a new one, and so does a new
//! day (migrations create partitions from the current month). Test processes that run side by side
//! take one Postgres advisory lock around the check and the build. A template is built under
//! another name and renamed when its migrations finished, so a killed run leaves no half-built one.

use chrono::{Days, NaiveDate, Utc};
use oxb_kernel_db::{Db, DbOptions};
use sqlx::{Connection, PgConnection};

/// Creates database `name` as a copy of the template, building the template first if needed.
pub(crate) async fn clone_into(url: &str, name: &str) {
    static TEMPLATE: tokio::sync::OnceCell<String> = tokio::sync::OnceCell::const_new();
    let template = TEMPLATE.get_or_init(|| ensure(url)).await;
    let mut conn = connect(url).await;
    run(
        &mut conn,
        &format!("CREATE DATABASE {name} TEMPLATE \"{template}\""),
    )
    .await;
    let _ = conn.close().await;
}

/// `url` with its database name replaced by `name` (the path before any `?`).
pub(crate) fn url_of(url: &str, name: &str) -> String {
    let (base, query) = url
        .split_once('?')
        .map_or((url, None), |(b, q)| (b, Some(q)));
    let cut = base
        .rfind('/')
        .expect("TEST_DATABASE_URL has a database name");
    let query = query.map(|q| format!("?{q}")).unwrap_or_default();
    format!("{}/{name}{query}", &base[..cut])
}

/// The name of a migrated template, building it when no process has yet.
async fn ensure(url: &str) -> String {
    let base = url.split('?').next().unwrap_or(url);
    let base = base.rsplit('/').next().unwrap_or(base);
    // Postgres cuts an identifier at 63 bytes: the rest of the name takes at most 34
    let prefix = format!("{}_tpl_", base.chars().take(24).collect::<String>());
    let today = Utc::now().date_naive();
    let name = format!("{prefix}{}_{:016x}", day(today), fingerprint());

    // the lock lives as long as this connection, so a panic below releases it too
    let mut lock = connect(url).await;
    sqlx::query("SELECT pg_advisory_lock(hashtextextended($1, 0))")
        .bind(&prefix)
        .execute(&mut lock)
        .await
        .expect("lock the template database");
    if !exists(&mut lock, &name).await {
        drop_stale(&mut lock, &prefix, today).await;
        let building = format!("{name}_new");
        run(
            &mut lock,
            &format!("DROP DATABASE IF EXISTS \"{building}\" WITH (FORCE)"),
        )
        .await;
        run(&mut lock, &format!("CREATE DATABASE \"{building}\"")).await;
        let mut opts = DbOptions::new(url_of(url, &building));
        opts.min_connections = 0;
        opts.max_connections = 2;
        let db = Db::connect_lazy(&opts).expect("template database url");
        oxb_kernel_db::migrate_up(&db)
            .await
            .expect("migrate the template database");
        // a database with an open connection can be neither renamed nor copied
        db.pool().close().await;
        run(
            &mut lock,
            &format!("ALTER DATABASE \"{building}\" RENAME TO \"{name}\""),
        )
        .await;
    }
    let _ = lock.close().await;
    name
}

/// A connection of its own with no statement timeout: creating and dropping databases can take
/// long on a loaded machine.
async fn connect(url: &str) -> PgConnection {
    let mut conn = PgConnection::connect(url)
        .await
        .expect("connect to TEST_DATABASE_URL");
    run(&mut conn, "SET statement_timeout = 0").await;
    conn
}

async fn run(conn: &mut PgConnection, sql: &str) {
    sqlx::query(sql)
        .execute(conn)
        .await
        .unwrap_or_else(|e| panic!("{sql}: {e}"));
}

async fn exists(conn: &mut PgConnection, name: &str) -> bool {
    sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_database WHERE datname = $1)")
        .bind(name)
        .fetch_one(conn)
        .await
        .expect("look up the template database")
}

/// Drops the templates of this base database built before yesterday (a run that started before
/// midnight may still be cloning yesterday's).
async fn drop_stale(conn: &mut PgConnection, prefix: &str, today: NaiveDate) {
    let names: Vec<String> =
        sqlx::query_scalar("SELECT datname::text FROM pg_database WHERE starts_with(datname, $1)")
            .bind(prefix)
            .fetch_all(&mut *conn)
            .await
            .expect("list the template databases");
    let oldest_kept = day(today.checked_sub_days(Days::new(1)).unwrap_or(today));
    for name in names {
        let built = name[prefix.len()..].split('_').next().unwrap_or_default();
        if built < oldest_kept.as_str() {
            run(
                conn,
                &format!("DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"),
            )
            .await;
        }
    }
}

fn day(date: NaiveDate) -> String {
    date.format("%Y%m%d").to_string()
}

/// FNV-1a over the version and checksum of every embedded migration.
fn fingerprint() -> u64 {
    oxb_kernel_db::MIGRATOR
        .iter()
        .flat_map(|m| {
            m.version
                .to_le_bytes()
                .into_iter()
                .chain(m.checksum.iter().copied())
        })
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
}
