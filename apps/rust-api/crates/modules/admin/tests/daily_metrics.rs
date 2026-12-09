//! The `daily_metrics` repository on `TEST_DATABASE_URL`; skipped when it is not set (ENG-440).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::BTreeMap;

use chrono::Utc;
use oxb_kernel_core::ids;
use oxb_mod_admin::app::{MetricsRepository, StoredMetric};
use oxb_mod_admin::infra::PgDailyMetrics;

fn row(date: &str, metric: &str, dim: &str, value: f64) -> StoredMetric {
    let mut dimensions = BTreeMap::new();
    if !dim.is_empty() {
        dimensions.insert("platform".to_string(), dim.to_string());
    }
    StoredMetric {
        date: date.into(),
        metric: metric.into(),
        dimension_key: dim.into(),
        dimensions,
        value,
    }
}

#[tokio::test]
async fn daily_metrics_repo() {
    let Some(db) = oxb_kernel_testkit::db() else {
        return;
    };
    // Unique metric names keep the suite independent of the other rows of the table.
    let (m1, m2) = (
        format!("T1-{}", ids::new_string()),
        format!("T2-{}", ids::new_string()),
    );
    let repo = PgDailyMetrics;
    let day = "1901-05-06";
    let ms = [m1.clone(), m2.clone()];

    let mut tx = db.begin().await.unwrap();
    repo.replace_day(
        &mut tx,
        day,
        &ms,
        &[
            row(day, &m1, "", 1.0),
            row(day, &m1, "IOS", 2.0),
            row(day, &m2, "", 3.0),
        ],
        Utc::now(),
    )
    .await
    .unwrap();
    repo.replace_day(
        &mut tx,
        "1901-05-07",
        &ms,
        &[row("1901-05-07", &m1, "", 9.0)],
        Utc::now(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    assert!(!repo.metrics_empty(db.conn()).await.unwrap());

    // range filters the metric and the dates, and reads the dimensions back.
    let got = repo
        .range(db.conn(), std::slice::from_ref(&m1), day, day)
        .await
        .unwrap();
    assert_eq!(got.len(), 2);
    assert!(got.iter().all(|r| r.metric == m1 && r.date == day));
    let ios = got.iter().find(|r| r.dimension_key == "IOS").unwrap();
    assert_eq!(
        ios.dimensions.get("platform").map(String::as_str),
        Some("IOS")
    );
    assert_eq!(
        repo.range(db.conn(), &ms, day, "1901-05-07")
            .await
            .unwrap()
            .len(),
        4
    );
    assert!(
        repo.range(db.conn(), &ms, "1901-06-01", "1901-06-02")
            .await
            .unwrap()
            .is_empty()
    );

    // replace_day deletes only the given metrics of that day, then inserts the new rows.
    let mut tx = db.begin().await.unwrap();
    repo.replace_day(
        &mut tx,
        day,
        std::slice::from_ref(&m1),
        &[row(day, &m1, "", 5.0)],
        Utc::now(),
    )
    .await
    .unwrap();
    tx.commit().await.unwrap();
    let got = repo.range(db.conn(), &ms, day, day).await.unwrap();
    assert_eq!(got.len(), 2, "m1 rewritten to one row, m2 untouched");
    assert_eq!(got.iter().find(|r| r.metric == m1).unwrap().value, 5.0);
    assert_eq!(got.iter().find(|r| r.metric == m2).unwrap().value, 3.0);
    let other = repo
        .range(
            db.conn(),
            std::slice::from_ref(&m1),
            "1901-05-07",
            "1901-05-07",
        )
        .await
        .unwrap();
    assert_eq!(other.len(), 1, "another day untouched");

    // A rolled back replace changes nothing.
    let mut tx = db.begin().await.unwrap();
    repo.replace_day(&mut tx, day, &ms, &[], Utc::now())
        .await
        .unwrap();
    tx.rollback().await.unwrap();
    assert_eq!(repo.range(db.conn(), &ms, day, day).await.unwrap().len(), 2);
}
