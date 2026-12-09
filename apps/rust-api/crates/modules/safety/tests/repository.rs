//! The safety repositories (blocks, reports, flags, moderation reads) on Postgres
//! (`TEST_DATABASE_URL`, skipped when unset), RB-7.9.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{Duration, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_safety::app::{ModerationRepository, Repository};
use oxb_mod_safety::domain::{Block, Report, ReportSnapshot, UserFlag};
use oxb_mod_safety::infra::PgStore;
use serde_json::json;

fn report(reporter: &str, reported: &str) -> Report {
    let now = Utc::now();
    Report {
        id: ids::new_string(),
        reporter_id: reporter.into(),
        reported_id: reported.into(),
        reasons: vec!["SPAM_SCAM".into()],
        details: Some("d".into()),
        context: "PROFILE".into(),
        conversation_id: None,
        status: "OPEN".into(),
        priority: "NORMAL".into(),
        is_low_trust: false,
        resolution: None,
        resolved_by_id: None,
        resolved_at: None,
        created_at: now,
        updated_at: now,
    }
}

fn flag(user: &str, typ: &str) -> UserFlag {
    let now = Utc::now();
    UserFlag {
        id: ids::new_string(),
        user_id: user.into(),
        r#type: typ.into(),
        priority: "NORMAL".into(),
        details: Some(json!({"k": 1})),
        resolution: None,
        created_at: now,
        resolved_at: None,
        updated_at: now,
    }
}

#[tokio::test]
async fn blocks_are_idempotent_directional_and_deletable() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (a, b, c) = (
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
    );
    let blk = Block {
        id: ids::new_string(),
        blocker_id: a.clone(),
        blocked_id: b.clone(),
        created_at: Utc::now(),
    };
    assert!(r.create_block(db.conn(), &blk).await.unwrap());
    let again = Block {
        id: ids::new_string(),
        ..blk.clone()
    };
    assert!(
        !r.create_block(db.conn(), &again).await.unwrap(),
        "second block of the pair is a no-op"
    );
    assert!(r.is_blocked(db.conn(), &a, &b).await.unwrap());
    assert!(
        r.is_blocked(db.conn(), &b, &a).await.unwrap(),
        "either direction counts"
    );
    assert!(!r.is_blocked(db.conn(), &a, &c).await.unwrap());
    assert_eq!(r.blocked_ids(db.conn(), &a).await.unwrap(), vec![b.clone()]);
    assert_eq!(
        r.blocked_among(db.conn(), &a, &[b.clone(), c.clone()])
            .await
            .unwrap(),
        vec![b.clone()]
    );
    let exp = r.export(db.conn(), &a).await.unwrap();
    assert_eq!(exp.blocks.len(), 1);
    r.delete_blocks_of(db.conn(), &b).await.unwrap();
    assert!(!r.is_blocked(db.conn(), &a, &b).await.unwrap());
}

#[tokio::test]
async fn reports_open_lookup_update_snapshot_and_urgent() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (a, b) = (
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
    );
    let mut rep = report(&a, &b);
    r.create_report(db.conn(), &rep).await.unwrap();
    let since = Utc::now() - Duration::days(1);
    let open = r
        .open_report(db.conn(), &a, &b, since)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (open.id.as_str(), open.reasons.clone()),
        (rep.id.as_str(), vec!["SPAM_SCAM".to_string()])
    );
    assert!(
        r.open_report(db.conn(), &a, &b, Utc::now() + Duration::days(1))
            .await
            .unwrap()
            .is_none()
    );

    rep.reasons.push("HARASSMENT".into());
    rep.updated_at = Utc::now();
    r.update_report(db.conn(), &rep).await.unwrap();
    let open = r
        .open_report(db.conn(), &a, &b, since)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(open.reasons.len(), 2);

    let snap = ReportSnapshot {
        id: ids::new_string(),
        report_id: rep.id.clone(),
        profile_snapshot: Some(json!({"name": "x"})),
        chat_snapshot: None,
        created_at: Utc::now(),
    };
    r.create_snapshot(db.conn(), &snap).await.unwrap();
    assert_eq!(r.snapshots(db.conn(), &rep.id).await.unwrap().len(), 1);
    assert_eq!(
        r.evidence_counts(db.conn(), std::slice::from_ref(&rep.id))
            .await
            .unwrap()
            .get(&rep.id),
        Some(&1)
    );

    assert_eq!(
        r.trusted_open_reporters(db.conn(), &b, since)
            .await
            .unwrap(),
        1
    );
    r.raise_open_reports_to_urgent(db.conn(), &b, Utc::now())
        .await
        .unwrap();
    let got = r.report_by_id(db.conn(), &rep.id).await.unwrap().unwrap();
    assert_eq!(got.priority, "URGENT");
    assert_eq!(
        r.reported_user_of(db.conn(), &rep.id).await.unwrap(),
        Some(b.clone())
    );
    assert_eq!(r.count_open_reports(db.conn(), &b).await.unwrap(), 1);
    assert_eq!(
        r.open_reports_of_target(db.conn(), &b).await.unwrap().len(),
        1
    );
    assert_eq!(
        r.open_reported_among(db.conn(), &[b.clone(), a.clone()])
            .await
            .unwrap(),
        vec![b.clone()]
    );
    let stats = r
        .target_stats(db.conn(), std::slice::from_ref(&b))
        .await
        .unwrap();
    assert_eq!(stats[&b].open_reports, 1);
    assert_eq!(r.reports_by(db.conn(), &a, 10).await.unwrap().len(), 1);
    assert_eq!(
        r.reports_of_target(db.conn(), &b, &ids::new_string(), 10)
            .await
            .unwrap()
            .len(),
        1
    );
    assert!(
        r.reports_of_target(db.conn(), &b, &rep.id, 10)
            .await
            .unwrap()
            .is_empty(),
        "except_id"
    );
    assert_eq!(
        r.reports_about_members(db.conn(), std::slice::from_ref(&b), 5)
            .await
            .unwrap()
            .len(),
        1
    );
    let exp = r.export(db.conn(), &a).await.unwrap();
    assert_eq!(exp.reports.len(), 1);
}

#[tokio::test]
async fn closing_a_report_counts_dismissals_and_drops_it_from_open() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (a, b, staff) = (
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
    );
    let rep = report(&a, &b);
    r.create_report(db.conn(), &rep).await.unwrap();
    let at = Utc::now();
    assert!(
        r.close_report(
            db.conn(),
            &rep.id,
            "DISMISSED",
            "NOT_A_VIOLATION",
            &staff,
            at
        )
        .await
        .unwrap()
    );
    assert!(
        !r.close_report(
            db.conn(),
            &rep.id,
            "DISMISSED",
            "NOT_A_VIOLATION",
            &staff,
            at
        )
        .await
        .unwrap(),
        "already closed"
    );
    let since = at - Duration::days(1);
    assert_eq!(
        r.dismissed_as_not_a_violation(db.conn(), &a, since)
            .await
            .unwrap(),
        1
    );
    assert_eq!(r.count_open_reports(db.conn(), &b).await.unwrap(), 0);
    assert_eq!(
        r.trusted_open_reporters(db.conn(), &b, since)
            .await
            .unwrap(),
        0
    );
    let got = r.report_by_id(db.conn(), &rep.id).await.unwrap().unwrap();
    assert_eq!(
        (got.status.as_str(), got.resolved_by_id),
        ("DISMISSED", Some(staff.clone()))
    );

    let rep2 = report(&a, &b);
    r.create_report(db.conn(), &rep2).await.unwrap();
    r.close_reports(
        db.conn(),
        std::slice::from_ref(&rep2.id),
        "RESOLVED",
        "WARNED",
        &staff,
        at,
    )
    .await
    .unwrap();
    assert_eq!(
        r.report_by_id(db.conn(), &rep2.id)
            .await
            .unwrap()
            .unwrap()
            .status,
        "RESOLVED"
    );
    assert!(
        r.report_by_id(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn report_queue_filters_by_status_and_reason() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (a, b) = (
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
    );
    let mut rep = report(&a, &b);
    rep.reasons = vec!["UNDERAGE".into()];
    r.create_report(db.conn(), &rep).await.unwrap();
    let hits = r
        .report_queue(db.conn(), &["OPEN".to_string()], "UNDERAGE", 0, 1000)
        .await
        .unwrap();
    assert!(hits.iter().any(|x| x.id == rep.id));
    let none = r
        .report_queue(db.conn(), &["RESOLVED".to_string()], "UNDERAGE", 0, 1000)
        .await
        .unwrap();
    assert!(none.iter().all(|x| x.id != rep.id));
    let counts = r.counts(db.conn()).await.unwrap();
    assert!(counts.reports_by_status.get("OPEN").copied().unwrap_or(0) >= 1);
    assert!(counts.oldest_open_report_at.is_some());
    let day = Duration::days(1);
    let rs = r
        .reporters_between(db.conn(), Utc::now() - day, Utc::now() + day)
        .await
        .unwrap();
    assert!(rs.contains(&a));
}

#[tokio::test]
async fn flags_open_resolve_priority_and_auto_hidden() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sf")).await;
    let f = flag(&u, "AUTO_HIDDEN");
    r.create_flag(db.conn(), &f).await.unwrap();
    assert!(r.has_open_flag(db.conn(), &u, "AUTO_HIDDEN").await.unwrap());
    assert!(!r.has_open_flag(db.conn(), &u, "OTHER").await.unwrap());
    assert_eq!(
        r.open_flag(db.conn(), &u, "AUTO_HIDDEN")
            .await
            .unwrap()
            .unwrap()
            .id,
        f.id
    );
    assert!(r.auto_hidden_ids(db.conn()).await.unwrap().contains(&u));
    assert_eq!(
        r.flagged_among(db.conn(), std::slice::from_ref(&u))
            .await
            .unwrap(),
        vec![u.clone()]
    );
    r.set_flag_priority(db.conn(), &f.id, "URGENT", Utc::now())
        .await
        .unwrap();
    assert_eq!(
        r.flag_by_id(db.conn(), &f.id)
            .await
            .unwrap()
            .unwrap()
            .priority,
        "URGENT"
    );
    assert_eq!(r.flags_of(db.conn(), &u, 10).await.unwrap().len(), 1);
    assert!(
        r.flag_queue(db.conn(), "AUTO_HIDDEN", 0, 1000)
            .await
            .unwrap()
            .iter()
            .any(|x| x.id == f.id)
    );

    assert!(
        r.resolve_flag(db.conn(), &u, "AUTO_HIDDEN", "RESTORED", Utc::now())
            .await
            .unwrap()
    );
    assert!(
        !r.resolve_flag(db.conn(), &u, "AUTO_HIDDEN", "RESTORED", Utc::now())
            .await
            .unwrap()
    );
    assert!(!r.has_open_flag(db.conn(), &u, "AUTO_HIDDEN").await.unwrap());
    assert!(!r.auto_hidden_ids(db.conn()).await.unwrap().contains(&u));

    let f2 = flag(&u, "AUTO_HIDDEN");
    r.create_flag(db.conn(), &f2).await.unwrap();
    r.resolve_flag_by_id(db.conn(), &f2.id, "BANNED", Utc::now())
        .await
        .unwrap();
    let got = r.flag_by_id(db.conn(), &f2.id).await.unwrap().unwrap();
    assert_eq!(got.resolution.as_deref(), Some("BANNED"));
    assert!(got.resolved_at.is_some());
}

#[tokio::test]
async fn id_list_lookups_bind_typed_uuids_and_skip_malformed_ids() {
    // ENG-600: `col = ANY($1::uuid[])` so the column's index serves the lookup; a string that is
    // not a UUID matches nothing instead of failing the cast.
    let Some(db) = db() else { return };
    let r = PgStore;
    let (a, b) = (
        seed_user(&db, &email("sf")).await,
        seed_user(&db, &email("sf")).await,
    );
    let blk = Block {
        id: ids::new_string(),
        blocker_id: a.clone(),
        blocked_id: b.clone(),
        created_at: Utc::now(),
    };
    r.create_block(db.conn(), &blk).await.unwrap();
    r.create_report(db.conn(), &report(&a, &b)).await.unwrap();
    r.create_flag(db.conn(), &flag(&b, "AUTO_HIDDEN"))
        .await
        .unwrap();
    let ids = vec!["not-a-uuid".to_owned(), b.clone()];
    assert_eq!(
        r.blocked_among(db.conn(), &a, &ids).await.unwrap(),
        vec![b.clone()]
    );
    assert_eq!(
        r.flagged_among(db.conn(), &ids).await.unwrap(),
        vec![b.clone()]
    );
    assert_eq!(
        r.open_reported_among(db.conn(), &ids).await.unwrap(),
        vec![b.clone()]
    );
    let stats = r.target_stats(db.conn(), &ids).await.unwrap();
    assert!(
        stats
            .get(&b)
            .is_some_and(|s| s.auto_hidden && s.open_reports == 1)
    );
    assert!(
        r.flagged_among(db.conn(), &["nope".to_owned()])
            .await
            .unwrap()
            .is_empty()
    );
}
