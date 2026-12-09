//! The moderation repository (actions, ban list, appeals, claims) on Postgres
//! (`TEST_DATABASE_URL`, skipped when unset), RB-7.9.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{Duration, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::Db;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_moderation::app::Repository;
use oxb_mod_moderation::domain::{Action, Appeal, BanEntry};
use oxb_mod_moderation::infra::PgStore;

fn action(user: &str, typ: &str) -> Action {
    Action {
        id: ids::new_string(),
        user_id: user.into(),
        r#type: typ.into(),
        reason: "SPAM".into(),
        note: "n".into(),
        expires_at: None,
        actor_id: None,
        report_id: None,
        acknowledged_at: None,
        created_at: Utc::now(),
    }
}

fn ban(hash: &str, user: Option<&str>, action_id: Option<&str>) -> BanEntry {
    BanEntry {
        id: ids::new_string(),
        kind: "EMAIL".into(),
        value_hash: hash.into(),
        reason: "r".into(),
        note: None,
        user_id: user.map(Into::into),
        action_id: action_id.map(Into::into),
        actor_id: None,
        created_at: Utc::now(),
    }
}

fn appeal(user: &str, action_id: &str) -> Appeal {
    let now = Utc::now();
    Appeal {
        id: ids::new_string(),
        user_id: user.into(),
        action_id: action_id.into(),
        sanction_type: "BAN".into(),
        message: "please".into(),
        locale: "en".into(),
        status: "PENDING".into(),
        note: None,
        decided_by_id: None,
        decided_at: None,
        ip: None,
        created_at: now,
        updated_at: now,
    }
}

async fn user(db: &Db) -> String {
    seed_user(db, &email("md")).await
}

#[tokio::test]
async fn actions_notices_acknowledge_and_latest() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = user(&db).await;
    let warn = action(&u, "WARN");
    let sus = action(&u, "SUSPEND");
    r.create_action(db.conn(), &warn).await.unwrap();
    r.create_action(db.conn(), &sus).await.unwrap();
    assert_eq!(r.actions_of(db.conn(), &u, 10).await.unwrap().len(), 2);
    assert_eq!(r.actions_of(db.conn(), &u, 1).await.unwrap().len(), 1);
    assert_eq!(
        r.action_by_id(db.conn(), &warn.id)
            .await
            .unwrap()
            .unwrap()
            .r#type,
        "WARN"
    );
    assert_eq!(
        r.actions_by_id(db.conn(), &[warn.id.clone(), sus.id.clone()])
            .await
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        r.latest_suspend_id(db.conn(), &u).await.unwrap(),
        Some(sus.id.clone())
    );
    assert_eq!(
        r.latest_action(db.conn(), &u, "WARN")
            .await
            .unwrap()
            .unwrap()
            .id,
        warn.id
    );
    assert!(
        r.latest_action(db.conn(), &u, "BAN")
            .await
            .unwrap()
            .is_none()
    );

    let before = r.notices(db.conn(), &u).await.unwrap();
    assert!(
        before.iter().any(|a| a.id == warn.id),
        "unacknowledged warn is a notice"
    );
    r.acknowledge(db.conn(), &u, &warn.id, Utc::now())
        .await
        .unwrap();
    let after = r.notices(db.conn(), &u).await.unwrap();
    assert!(after.iter().all(|a| a.id != warn.id));
    assert!(
        r.action_by_id(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn ban_entries_insert_find_page_and_delete() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = user(&db).await;
    let a = action(&u, "BAN");
    r.create_action(db.conn(), &a).await.unwrap();
    let h1 = format!("h-{}", ids::new_string());
    let h2 = format!("h-{}", ids::new_string());
    let e1 = ban(&h1, Some(&u), Some(&a.id));
    let e2 = ban(&h2, Some(&u), Some(&a.id));
    assert_eq!(
        r.insert_ban_entries(db.conn(), &[e1.clone(), e2.clone()])
            .await
            .unwrap(),
        2
    );
    assert_eq!(
        r.insert_ban_entries(db.conn(), &[ban(&h1, None, None)])
            .await
            .unwrap(),
        0,
        "a repeated hash inserts nothing"
    );
    assert_eq!(
        r.find_ban_entry(db.conn(), &[ids::new_string(), h2.clone()])
            .await
            .unwrap()
            .unwrap()
            .id,
        e2.id
    );
    assert_eq!(
        r.ban_entry_by_hash(db.conn(), &h1)
            .await
            .unwrap()
            .unwrap()
            .id,
        e1.id
    );
    assert_eq!(
        r.ban_entry_by_id(db.conn(), &e1.id)
            .await
            .unwrap()
            .unwrap()
            .value_hash,
        h1
    );
    assert_eq!(
        r.count_ban_entries_of_actions(db.conn(), std::slice::from_ref(&a.id))
            .await
            .unwrap()
            .get(&a.id),
        Some(&2)
    );
    let page = r.ban_entries(db.conn(), None, 2).await.unwrap();
    assert_eq!(page.len(), 2);
    let banned = r
        .banned_between(
            db.conn(),
            Utc::now() - Duration::days(1),
            Utc::now() + Duration::days(1),
        )
        .await
        .unwrap();
    assert!(banned.contains(&u));

    r.delete_ban_entry(db.conn(), &e1.id).await.unwrap();
    assert!(
        r.ban_entry_by_id(db.conn(), &e1.id)
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        r.delete_ban_entries_of_bans(db.conn(), &u).await.unwrap(),
        1
    );
}

#[tokio::test]
async fn appeals_are_one_per_action_and_decided_once() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (u, staff) = (user(&db).await, user(&db).await);
    let a = action(&u, "BAN");
    r.create_action(db.conn(), &a).await.unwrap();
    let ap = appeal(&u, &a.id);
    assert!(r.create_appeal(db.conn(), &ap).await.unwrap());
    assert!(
        !r.create_appeal(db.conn(), &appeal(&u, &a.id))
            .await
            .unwrap(),
        "one appeal per action"
    );
    assert_eq!(
        r.appeal_by_id(db.conn(), &ap.id)
            .await
            .unwrap()
            .unwrap()
            .message,
        "please"
    );
    assert_eq!(
        r.appeal_by_action(db.conn(), &a.id)
            .await
            .unwrap()
            .unwrap()
            .id,
        ap.id
    );
    assert!(r.pending_appeals(db.conn()).await.unwrap() >= 1);
    let pending = r
        .appeals_by_status(db.conn(), "PENDING", 0, 1000)
        .await
        .unwrap();
    assert!(pending.iter().any(|x| x.id == ap.id));

    assert!(
        r.decide_appeal(db.conn(), &ap.id, "UPHELD", "no", &staff, Utc::now())
            .await
            .unwrap()
    );
    assert!(
        !r.decide_appeal(db.conn(), &ap.id, "OVERTURNED", "yes", &staff, Utc::now())
            .await
            .unwrap(),
        "a decided appeal is final"
    );
    let got = r.appeal_by_id(db.conn(), &ap.id).await.unwrap().unwrap();
    assert_eq!(
        (got.status.as_str(), got.decided_by_id),
        ("UPHELD", Some(staff))
    );
    let still = r
        .appeals_by_status(db.conn(), "PENDING", 0, 1000)
        .await
        .unwrap();
    assert!(still.iter().all(|x| x.id != ap.id));
}

#[tokio::test]
async fn claims_exclude_others_expire_and_release() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let (m1, m2) = (user(&db).await, user(&db).await);
    let item = ids::new_string();
    let now = Utc::now();
    let exp = now + Duration::minutes(10);
    assert!(
        r.take_claim(db.conn(), "REPORT", &item, &m1, exp, now)
            .await
            .unwrap()
    );
    assert!(
        r.take_claim(db.conn(), "REPORT", &item, &m1, exp, now)
            .await
            .unwrap(),
        "owner renews"
    );
    assert!(
        !r.take_claim(db.conn(), "REPORT", &item, &m2, exp, now)
            .await
            .unwrap(),
        "held by another"
    );
    let live = r
        .live_claims(db.conn(), "REPORT", std::slice::from_ref(&item), now)
        .await
        .unwrap();
    assert_eq!(
        (live.len(), live[0].moderator_id.as_str()),
        (1, m1.as_str())
    );
    assert_eq!(r.count_live_claims(db.conn(), &m1, now).await.unwrap(), 1);

    // an expired claim can be taken over and is swept
    let later = now + Duration::minutes(20);
    assert!(
        r.live_claims(db.conn(), "REPORT", std::slice::from_ref(&item), later)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        r.take_claim(
            db.conn(),
            "REPORT",
            &item,
            &m2,
            later + Duration::minutes(5),
            later
        )
        .await
        .unwrap()
    );
    r.release_claim(db.conn(), "REPORT", &item, &m1)
        .await
        .unwrap();
    assert_eq!(
        r.count_live_claims(db.conn(), &m2, later).await.unwrap(),
        1,
        "release by a non-owner is a no-op"
    );
    r.release_claim(db.conn(), "REPORT", &item, &m2)
        .await
        .unwrap();
    assert_eq!(r.count_live_claims(db.conn(), &m2, later).await.unwrap(), 0);

    let other = ids::new_string();
    r.take_claim(db.conn(), "REPORT", &other, &m1, exp, now)
        .await
        .unwrap();
    r.drop_claims(db.conn(), "REPORT", std::slice::from_ref(&other))
        .await
        .unwrap();
    assert!(
        r.live_claims(db.conn(), "REPORT", std::slice::from_ref(&other), now)
            .await
            .unwrap()
            .is_empty()
    );
    r.take_claim(
        db.conn(),
        "REPORT",
        &other,
        &m1,
        now - Duration::minutes(1),
        now - Duration::minutes(2),
    )
    .await
    .unwrap();
    r.sweep_claims(db.conn(), now).await.unwrap();
}
