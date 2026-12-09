//! `PgSupport` on a Postgres migrated by `oxb_bin_cli migrate` (RB-5.6, ENG-593):
//! `TEST_DATABASE_URL`; skipped when it is not set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::Utc;
use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};
use oxb_kernel_core::ids;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_support::app::Repository;
use oxb_mod_support::domain::{GROUP_SAFETY, ListFilter, Request};
use oxb_mod_support::infra::PgSupport;

fn request(user: Option<&str>, category: SupportCategory) -> Request {
    Request {
        id: ids::new_string(),
        user_id: user.map(str::to_owned),
        email: Some("a@example.test".into()),
        category,
        message: "something is wrong".into(),
        app_version: Some("1.2.3".into()),
        platform: Some("IOS".into()),
        locale: Some("en".into()),
        attachment_file_id: None,
        status: SupportRequestStatus::Open,
        admin_note: None,
        closed_by_id: None,
        closed_at: None,
        created_at: Utc::now(),
    }
}

#[tokio::test]
async fn create_find_and_close() {
    let Some(db) = db() else { return };
    let (s, u, admin) = (
        PgSupport,
        seed_user(&db, &email("sup")).await,
        seed_user(&db, &email("adm")).await,
    );
    let r = request(Some(&u), SupportCategory::Safety);
    s.create(db.conn(), &r).await.unwrap();
    let got = s.find(db.conn(), &r.id).await.unwrap().unwrap();
    assert_eq!(got.id, r.id);
    assert_eq!(got.user_id.as_deref(), Some(u.as_str()));
    assert_eq!(got.category, SupportCategory::Safety);
    assert_eq!(got.status, SupportRequestStatus::Open);
    assert!(got.closed_at.is_none() && got.admin_note.is_none());
    assert!(
        s.find(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );

    // close only while OPEN, keeps an earlier note when none is given
    let now = Utc::now();
    assert!(
        !s.close(db.conn(), &ids::new_string(), &admin, None, now)
            .await
            .unwrap()
    );
    assert!(
        s.close(db.conn(), &r.id, &admin, Some("done"), now)
            .await
            .unwrap()
    );
    assert!(
        !s.close(db.conn(), &r.id, &admin, Some("again"), now)
            .await
            .unwrap(),
        "already closed"
    );
    let got = s.find(db.conn(), &r.id).await.unwrap().unwrap();
    assert_eq!(got.status, SupportRequestStatus::Closed);
    assert_eq!(got.admin_note.as_deref(), Some("done"));
    assert_eq!(got.closed_by_id.as_deref(), Some(admin.as_str()));
    assert!(got.closed_at.is_some());

    // anonymous request, no note: admin_note stays NULL
    let anon = request(None, SupportCategory::Bug);
    s.create(db.conn(), &anon).await.unwrap();
    assert!(
        s.close(db.conn(), &anon.id, &admin, None, now)
            .await
            .unwrap()
    );
    let got = s.find(db.conn(), &anon.id).await.unwrap().unwrap();
    assert!(got.user_id.is_none() && got.admin_note.is_none());
}

#[tokio::test]
async fn list_group_filters_cursor_and_count() {
    let Some(db) = db() else { return };
    let (s, admin) = (PgSupport, seed_user(&db, &email("adm")).await);
    let safety = request(None, SupportCategory::Safety);
    let bug1 = request(None, SupportCategory::Bug);
    let bug2 = request(None, SupportCategory::Bug);
    for r in [&safety, &bug1, &bug2] {
        s.create(db.conn(), r).await.unwrap();
    }
    s.close(db.conn(), &bug2.id, &admin, None, Utc::now())
        .await
        .unwrap();

    let all = ListFilter::default();
    let ids_of = |v: Vec<Request>| v.into_iter().map(|r| r.id).collect::<Vec<_>>();
    // group SAFETY: only SAFETY, oldest id first
    let g = ids_of(
        s.list_group(db.conn(), all, GROUP_SAFETY, None, 100_000)
            .await
            .unwrap(),
    );
    assert!(g.contains(&safety.id) && !g.contains(&bug1.id));
    // the other group excludes SAFETY, ascending by id, after a cursor
    let rest = ids_of(
        s.list_group(db.conn(), all, GROUP_SAFETY + 1, None, 100_000)
            .await
            .unwrap(),
    );
    assert!(!rest.contains(&safety.id));
    let p1 = rest.iter().position(|i| *i == bug1.id).unwrap();
    let p2 = rest.iter().position(|i| *i == bug2.id).unwrap();
    assert!(p1 < p2);
    let after = ids_of(
        s.list_group(db.conn(), all, GROUP_SAFETY + 1, Some(&bug1.id), 100_000)
            .await
            .unwrap(),
    );
    assert!(after.contains(&bug2.id) && !after.contains(&bug1.id));
    assert_eq!(
        s.list_group(db.conn(), all, GROUP_SAFETY + 1, None, 1)
            .await
            .unwrap()
            .len(),
        1
    );

    // status / category filters
    let open_bug = ListFilter {
        status: Some(SupportRequestStatus::Open),
        category: Some(SupportCategory::Bug),
    };
    let f = ids_of(
        s.list_group(db.conn(), open_bug, GROUP_SAFETY + 1, None, 100_000)
            .await
            .unwrap(),
    );
    assert!(f.contains(&bug1.id) && !f.contains(&bug2.id));
    let closed = ListFilter {
        status: Some(SupportRequestStatus::Closed),
        category: None,
    };
    assert!(s.count(db.conn(), closed).await.unwrap() >= 1);
    assert!(s.count(db.conn(), all).await.unwrap() >= 3);
    assert!(s.count(db.conn(), open_bug).await.unwrap() >= 1);
}
