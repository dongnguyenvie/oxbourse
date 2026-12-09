//! The subscriptions repository (store transactions, entitlements, notifications, metrics SQL) on
//! Postgres (`TEST_DATABASE_URL`, skipped when unset), RB-7.9.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{Duration, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_subscriptions::app::Repository;
use oxb_mod_subscriptions::domain::{Entitlement, StoreNotification, StoreTransaction};
use oxb_mod_subscriptions::infra::PgStore;
use serde_json::{Value, json};

fn tx(user: &str, original: &str, payload: Value) -> StoreTransaction {
    let now = Utc::now();
    StoreTransaction {
        id: ids::new_string(),
        user_id: user.into(),
        store: "APP_STORE".into(),
        product_id: "plus.monthly".into(),
        original_transaction_id: original.into(),
        transaction_id: ids::new_string(),
        environment: "PRODUCTION".into(),
        purchased_at: now,
        expires_at: now + Duration::days(30),
        auto_renew: true,
        status: "ACTIVE".into(),
        revoked_at: None,
        is_trial: false,
        offer_type: None,
        payload,
        created_at: now,
        updated_at: now,
    }
}

fn ent(user: &str, t: &StoreTransaction, plan: &str) -> Entitlement {
    let now = Utc::now();
    Entitlement {
        id: ids::new_string(),
        user_id: user.into(),
        plan: plan.into(),
        transaction_id: Some(t.id.clone()),
        source: "STORE".into(),
        starts_at: now - Duration::hours(1),
        expires_at: t.expires_at,
        status: "ACTIVE".into(),
        created_at: now,
        updated_at: now,
    }
}

#[tokio::test]
async fn transactions_create_read_update_and_unique_original() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sb")).await;
    let orig = format!("orig-{}", ids::new_string());
    let mut t = tx(&u, &orig, json!({}));
    r.create_transaction(db.conn(), &t).await.unwrap();
    assert!(
        r.create_transaction(db.conn(), &tx(&u, &orig, json!({})))
            .await
            .is_err(),
        "unique per store + original id"
    );
    assert_eq!(
        r.transaction_by_id(db.conn(), &t.id)
            .await
            .unwrap()
            .unwrap()
            .original_transaction_id,
        orig
    );
    assert_eq!(
        r.transaction_by_original(db.conn(), "APP_STORE", &orig)
            .await
            .unwrap()
            .unwrap()
            .id,
        t.id
    );
    assert!(
        r.transaction_by_original(db.conn(), "GOOGLE_PLAY", &orig)
            .await
            .unwrap()
            .is_none()
    );
    t.auto_renew = false;
    t.status = "GRACE".into();
    t.updated_at = Utc::now();
    r.update_transaction(db.conn(), &t).await.unwrap();
    let got = r
        .transaction_by_id(db.conn(), &t.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((got.status.as_str(), got.auto_renew), ("GRACE", false));
    assert!(
        r.transaction_by_id(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
    let live = r.live_transactions(db.conn(), "", 1000).await.unwrap();
    assert!(live.iter().any(|x| x.id == t.id), "GRACE is live");
}

#[tokio::test]
async fn entitlement_upsert_is_per_transaction_and_current_reads_filter() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sb")).await;
    let t = tx(&u, &format!("o-{}", ids::new_string()), json!({}));
    r.create_transaction(db.conn(), &t).await.unwrap();
    let mut e = ent(&u, &t, "PLUS");
    r.upsert_store_entitlement(db.conn(), &e).await.unwrap();
    e.id = ids::new_string();
    e.plan = "GOLD".into();
    r.upsert_store_entitlement(db.conn(), &e).await.unwrap();
    let now = Utc::now();
    let plans = r.current_plans(db.conn(), &u, now).await.unwrap();
    assert_eq!(plans.len(), 1, "one row per transaction");
    assert_eq!(plans[0].plan, "GOLD");
    assert!(
        r.current_entitlement(db.conn(), &u, Some("GOLD"), now)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        r.current_entitlement(db.conn(), &u, Some("PLUS"), now)
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        r.current_entitlement(db.conn(), &u, None, now + Duration::days(31))
            .await
            .unwrap()
            .is_none()
    );
    assert_eq!(
        r.paid_among(db.conn(), std::slice::from_ref(&u), Some("GOLD"), now)
            .await
            .unwrap(),
        vec![u.clone()]
    );
    assert!(
        r.paid_among(db.conn(), std::slice::from_ref(&u), Some("PLUS"), now)
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        r.paid_among(db.conn(), std::slice::from_ref(&u), None, now)
            .await
            .unwrap(),
        vec![u.clone()]
    );
}

#[tokio::test]
async fn expire_and_end_transactions_update_the_entitlement() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sb")).await;
    let mut t = tx(&u, &format!("o-{}", ids::new_string()), json!({}));
    t.expires_at = Utc::now() - Duration::minutes(5);
    r.create_transaction(db.conn(), &t).await.unwrap();
    let mut e = ent(&u, &t, "PLUS");
    e.starts_at = Utc::now() - Duration::days(31);
    r.upsert_store_entitlement(db.conn(), &e).await.unwrap();
    let now = Utc::now();
    let due = r.due_entitlements(db.conn(), now, 1000).await.unwrap();
    assert!(
        due.iter().any(|x| x.user_id == u),
        "past expires_at and still current"
    );
    r.expire_transaction(db.conn(), &t.id, now).await.unwrap();
    assert_eq!(
        r.transaction_by_id(db.conn(), &t.id)
            .await
            .unwrap()
            .unwrap()
            .status,
        "EXPIRED"
    );
    assert!(
        r.current_plans(db.conn(), &u, now - Duration::days(1))
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        r.due_entitlements(db.conn(), now, 1000)
            .await
            .unwrap()
            .iter()
            .all(|x| x.user_id != u)
    );

    // end: expires the entitlement now even when it ran further
    let u2 = seed_user(&db, &email("sb")).await;
    let t2 = tx(&u2, &format!("o-{}", ids::new_string()), json!({}));
    r.create_transaction(db.conn(), &t2).await.unwrap();
    r.upsert_store_entitlement(db.conn(), &ent(&u2, &t2, "PLUS"))
        .await
        .unwrap();
    r.end_transaction(db.conn(), &t2.id, now).await.unwrap();
    let got = r
        .transaction_by_id(db.conn(), &t2.id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!((got.status.as_str(), got.auto_renew), ("EXPIRED", false));
    assert!(
        r.current_plans(db.conn(), &u2, now + Duration::seconds(1))
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn notifications_are_claimed_once_and_marked_processed() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let nid = format!("n-{}", ids::new_string());
    let now = Utc::now();
    let n = StoreNotification {
        id: ids::new_string(),
        store: "APP_STORE".into(),
        notification_id: nid.clone(),
        r#type: "DID_RENEW".into(),
        subtype: None,
        payload: json!({"a": 1}),
        received_at: now,
        processed_at: None,
        created_at: now,
    };
    r.create_notification(db.conn(), &n).await.unwrap();
    let dup = StoreNotification {
        id: ids::new_string(),
        ..n.clone()
    };
    assert!(
        r.create_notification(db.conn(), &dup).await.is_err(),
        "unique per store + notification id"
    );
    assert!(
        r.notification(db.conn(), "APP_STORE", &nid)
            .await
            .unwrap()
            .unwrap()
            .processed_at
            .is_none()
    );
    r.mark_notification_processed(db.conn(), &n.id, now)
        .await
        .unwrap();
    assert!(
        r.notification(db.conn(), "APP_STORE", &nid)
            .await
            .unwrap()
            .unwrap()
            .processed_at
            .is_some()
    );
    assert!(
        r.notification(db.conn(), "GOOGLE_PLAY", &nid)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn purge_and_export_cover_the_member() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sb")).await;
    let t = tx(&u, &format!("o-{}", ids::new_string()), json!({}));
    r.create_transaction(db.conn(), &t).await.unwrap();
    r.upsert_store_entitlement(db.conn(), &ent(&u, &t, "PLUS"))
        .await
        .unwrap();
    let exp = r.export(db.conn(), &u).await.unwrap();
    assert_eq!(exp.transactions.len(), 1);
    assert_eq!(exp.entitlements.len(), 1);
    r.purge(db.conn(), &u).await.unwrap();
    assert!(
        r.transaction_by_id(db.conn(), &t.id)
            .await
            .unwrap()
            .is_none()
    );
    let exp = r.export(db.conn(), &u).await.unwrap();
    assert!(exp.transactions.is_empty() && exp.entitlements.is_empty());
}

#[tokio::test]
async fn metrics_best_plan_per_member_and_production_revenue() {
    let Some(db) = db() else { return };
    let r = PgStore;
    let u = seed_user(&db, &email("sb")).await;
    // The tail of a UUID v7 is random; its head is the timestamp, so two runs close in time
    // would share the head and count each other's rows.
    let id = ids::new_string();
    let cur = format!("Z{}", &id[id.len() - 5..]).to_uppercase();
    let payload = json!({"transaction": {"currency": cur, "price": 4990}});
    let t1 = tx(&u, &format!("o-{}", ids::new_string()), payload.clone());
    let t2 = tx(&u, &format!("o-{}", ids::new_string()), payload);
    let mut sandbox = tx(
        &u,
        &format!("o-{}", ids::new_string()),
        json!({"transaction": {"currency": cur, "price": 1000}}),
    );
    sandbox.environment = "SANDBOX".into();
    for t in [&t1, &t2, &sandbox] {
        r.create_transaction(db.conn(), t).await.unwrap();
    }
    r.upsert_store_entitlement(db.conn(), &ent(&u, &t1, "PLUS"))
        .await
        .unwrap();
    r.upsert_store_entitlement(db.conn(), &ent(&u, &t2, "GOLD"))
        .await
        .unwrap();

    let rev = r
        .revenue(
            db.conn(),
            Utc::now() - Duration::hours(1),
            Utc::now() + Duration::hours(1),
        )
        .await
        .unwrap();
    let mine = rev
        .iter()
        .find(|x| x.currency.as_deref() == Some(cur.as_str()))
        .unwrap();
    assert_eq!(
        (mine.store.as_str(), mine.count),
        ("APP_STORE", 2),
        "sandbox is not revenue"
    );
    assert!(
        (mine.value.unwrap() - 9.98).abs() < 1e-6,
        "price is milli-units: 4990 -> 4.99"
    );

    let counts = r.active_subscriptions(db.conn(), Utc::now()).await.unwrap();
    assert!(counts.iter().any(|c| c.plan == "GOLD" && c.value >= 1));
}
