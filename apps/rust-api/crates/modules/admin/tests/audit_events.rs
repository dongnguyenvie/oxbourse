//! `admin_audit_events` reads on `TEST_DATABASE_URL`; skipped when it is not set (ENG-440).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{DateTime, Duration, Utc};
use oxb_kernel_core::ids;
use oxb_mod_admin::app::{AuditFilter, AuditLogRepository};
use oxb_mod_admin::infra::PgStore;

async fn insert(
    db: &oxb_kernel_db::Db,
    actor: Option<&str>,
    action: &str,
    target: Option<&str>,
    at: DateTime<Utc>,
) -> String {
    let id = ids::new_string();
    sqlx::query(
        "INSERT INTO admin_audit_events (id, actor_id, action, entity_type, target_user_id, \
         before_state, created_at) VALUES ($1::uuid, $2::uuid, $3, 'user', $4::uuid, '{\"a\":1}', $5)",
    )
    .bind(&id)
    .bind(actor)
    .bind(action)
    .bind(target)
    .bind(at)
    .execute(db.pool())
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn audit_events_repo() {
    let Some(db) = oxb_kernel_testkit::db() else {
        return;
    };
    let email = oxb_kernel_testkit::email("audit");
    let actor = oxb_kernel_testkit::seed_staff(&db, &email, "admin", "x", None).await;
    let target = oxb_kernel_testkit::seed_user(&db, &oxb_kernel_testkit::email("t")).await;
    let (a1, a2) = (
        format!("t.one.{}", ids::new_string()),
        format!("t.two.{}", ids::new_string()),
    );
    let now = Utc::now();
    let e1 = insert(
        &db,
        Some(&actor),
        &a1,
        Some(&target),
        now - Duration::hours(3),
    )
    .await;
    let e2 = insert(
        &db,
        Some(&actor),
        &a2,
        Some(&target),
        now - Duration::hours(2),
    )
    .await;
    let e3 = insert(&db, None, &a1, None, now - Duration::hours(1)).await;
    let repo = PgStore;
    let q = |f: AuditFilter, after: Option<String>, limit: i64| {
        let db = &db;
        let repo = &repo;
        async move {
            repo.query_audit(db.conn(), &f, after.as_deref(), limit)
                .await
                .unwrap()
        }
    };

    // actor filter: newest first, actor email joined.
    let rows = q(
        AuditFilter {
            actor_id: Some(actor.clone()),
            ..Default::default()
        },
        None,
        10,
    )
    .await;
    assert_eq!(
        rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        [e2.as_str(), e1.as_str()]
    );
    assert_eq!(rows[0].actor_email.as_deref(), Some(email.as_str()));
    assert_eq!(rows[0].before, Some(serde_json::json!({"a": 1})));
    // target filter, action filter (a null actor has no email).
    let rows = q(
        AuditFilter {
            target_user_id: Some(target.clone()),
            ..Default::default()
        },
        None,
        10,
    )
    .await;
    assert_eq!(rows.len(), 2);
    let rows = q(
        AuditFilter {
            action: Some(a1.clone()),
            ..Default::default()
        },
        None,
        10,
    )
    .await;
    assert_eq!(
        rows.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(),
        [e3.as_str(), e1.as_str()]
    );
    assert_eq!(rows[0].actor_email, None);
    // date range.
    let f = AuditFilter {
        action: Some(a1.clone()),
        from: Some(now - Duration::hours(2)),
        to: Some(now),
        ..Default::default()
    };
    assert_eq!(q(f, None, 10).await.len(), 1);
    // keyset: after the newest id, with a limit.
    let f = AuditFilter {
        action: Some(a1.clone()),
        ..Default::default()
    };
    let rows = q(f, Some(e3.clone()), 1).await;
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].id, e1);
    // a malformed id never matches.
    let f = AuditFilter {
        actor_id: Some("nope".into()),
        ..Default::default()
    };
    assert!(q(f, None, 10).await.is_empty());
}
