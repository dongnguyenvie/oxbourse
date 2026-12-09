//! `PgStore` (push tokens, preferences, consents, suppressions, campaigns, deliveries) on a
//! Postgres migrated by `oxb_bin_cli migrate` (RB-5.6, ENG-593): `TEST_DATABASE_URL`; skipped when
//! it is not set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{Duration, Utc};
use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};
use oxb_kernel_core::ids;
use oxb_kernel_db::Db;
use oxb_kernel_testkit::{count_of, db, email, seed_user};
use oxb_mod_notifications::app::{
    CampaignRepository, Consent, ConsentEvent, ConsentRepository, DeliveryRepository, Repository,
    Suppression, TokenWrite, Transition,
};
use oxb_mod_notifications::domain::campaign::{Campaign, CampaignContentRequest, Delivery};
use oxb_mod_notifications::infra::PgStore;

async fn user(db: &Db) -> String {
    seed_user(db, &email("ntf")).await
}

fn tw(user_id: &str, device: &str, token: &str) -> TokenWrite {
    TokenWrite {
        id: ids::new_string(),
        user_id: user_id.to_owned(),
        device_id: device.to_owned(),
        token: token.to_owned(),
        platform: "IOS".into(),
        locale: "en".into(),
        now: Utc::now(),
    }
}

fn tok() -> String {
    format!("ExponentPushToken[{}]", ids::new_string())
}

#[tokio::test]
async fn push_tokens_upsert_free_delete_disable() {
    let Some(db) = db() else { return };
    let (s, u, other) = (PgStore, user(&db).await, user(&db).await);
    let (t1, t2) = (tok(), tok());

    s.upsert_token(db.conn(), &tw(&u, "dev1", &t1))
        .await
        .unwrap();
    assert_eq!(s.active_tokens(db.conn(), &u).await.unwrap().len(), 1);

    // same (user, device) with a new token: updated, still one row
    s.upsert_token(db.conn(), &tw(&u, "dev1", &t2))
        .await
        .unwrap();
    let rows = s.active_tokens(db.conn(), &u).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].token, t2);

    // a disabled token is re-enabled by the next upsert
    s.disable_tokens(db.conn(), std::slice::from_ref(&t2), Utc::now())
        .await
        .unwrap();
    assert!(s.active_tokens(db.conn(), &u).await.unwrap().is_empty());
    s.upsert_token(db.conn(), &tw(&u, "dev1", &t2))
        .await
        .unwrap();
    let rows = s.active_tokens(db.conn(), &u).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert!(rows[0].disabled_at.is_none());

    // free_token drops the token held by another (user, device) only
    s.free_token(db.conn(), &t2, &u, "dev1").await.unwrap();
    assert_eq!(s.active_tokens(db.conn(), &u).await.unwrap().len(), 1);
    s.free_token(db.conn(), &t2, &other, "devX").await.unwrap();
    assert!(s.active_tokens(db.conn(), &u).await.unwrap().is_empty());

    // delete_token is scoped to the owner
    let t3 = tok();
    s.upsert_token(db.conn(), &tw(&u, "dev2", &t3))
        .await
        .unwrap();
    s.delete_token(db.conn(), &other, &t3).await.unwrap();
    assert_eq!(s.active_tokens(db.conn(), &u).await.unwrap().len(), 1);
    s.delete_token(db.conn(), &u, &t3).await.unwrap();
    assert!(s.active_tokens(db.conn(), &u).await.unwrap().is_empty());
    // a malformed id is a no-op
    s.delete_token(db.conn(), "nope", &t3).await.unwrap();
    assert!(s.active_tokens(db.conn(), "nope").await.unwrap().is_empty());
}

#[tokio::test]
async fn delete_tokens_by_device_or_all_and_stale_purge() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, user(&db).await);
    for d in ["a", "b"] {
        s.upsert_token(db.conn(), &tw(&u, d, &tok())).await.unwrap();
    }
    s.delete_tokens(db.conn(), &u, Some("a")).await.unwrap();
    let left = s.active_tokens(db.conn(), &u).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].device_id, "b");
    s.delete_tokens(db.conn(), &u, None).await.unwrap();
    assert!(s.active_tokens(db.conn(), &u).await.unwrap().is_empty());

    // stale purge: last_seen_at older than the cutoff goes, the rest stays
    let (old, fresh) = (user(&db).await, user(&db).await);
    let mut w = tw(&old, "d", &tok());
    w.now = Utc::now() - Duration::days(120);
    s.upsert_token(db.conn(), &w).await.unwrap();
    s.upsert_token(db.conn(), &tw(&fresh, "d", &tok()))
        .await
        .unwrap();
    let n = s
        .delete_stale_tokens(db.conn(), Utc::now() - Duration::days(90))
        .await
        .unwrap();
    assert!(n >= 1);
    assert!(s.active_tokens(db.conn(), &old).await.unwrap().is_empty());
    assert_eq!(s.active_tokens(db.conn(), &fresh).await.unwrap().len(), 1);
}

#[tokio::test]
async fn preferences_upsert() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, user(&db).await);
    assert!(s.preferences(db.conn(), &u).await.unwrap().is_none());
    // an empty body inserts the default (on)
    s.save_preferences(db.conn(), &u, None, Utc::now())
        .await
        .unwrap();
    assert!(
        s.preferences(db.conn(), &u)
            .await
            .unwrap()
            .unwrap()
            .new_message
    );
    s.save_preferences(db.conn(), &u, Some(false), Utc::now())
        .await
        .unwrap();
    assert!(
        !s.preferences(db.conn(), &u)
            .await
            .unwrap()
            .unwrap()
            .new_message
    );
    // an empty body keeps the toggle
    s.save_preferences(db.conn(), &u, None, Utc::now())
        .await
        .unwrap();
    assert!(
        !s.preferences(db.conn(), &u)
            .await
            .unwrap()
            .unwrap()
            .new_message
    );
    s.delete_preferences(db.conn(), &u).await.unwrap();
    assert!(s.preferences(db.conn(), &u).await.unwrap().is_none());
    assert!(s.preferences(db.conn(), "nope").await.unwrap().is_none());
}

fn consent(u: &str, opt_in: bool, source: &str) -> (Consent, ConsentEvent) {
    let now = Utc::now();
    (
        Consent {
            user_id: u.to_owned(),
            opt_in,
            source: source.to_owned(),
            changed_at: now,
        },
        ConsentEvent {
            id: ids::new_string(),
            user_id: u.to_owned(),
            opt_in,
            source: source.to_owned(),
            ip: Some("203.0.113.9".into()),
            user_agent: Some("ua/1".into()),
            created_at: now,
        },
    )
}

#[tokio::test]
async fn consent_upsert_appends_events_and_suppression_is_idempotent() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, user(&db).await);
    assert!(s.consent(db.conn(), &u).await.unwrap().is_none());

    let (c, e) = consent(&u, true, "SETTINGS");
    s.save_consent(db.conn(), &c, &e).await.unwrap();
    let created: chrono::DateTime<Utc> =
        sqlx::query_scalar("SELECT created_at FROM marketing_consents WHERE user_id = $1::uuid")
            .bind(&u)
            .fetch_one(db.pool())
            .await
            .unwrap();
    let (c2, e2) = consent(&u, false, "ONE_CLICK");
    s.save_consent(db.conn(), &c2, &e2).await.unwrap();
    let got = s.consent(db.conn(), &u).await.unwrap().unwrap();
    assert!(!got.opt_in);
    assert_eq!(got.source, "ONE_CLICK");
    let created2: chrono::DateTime<Utc> =
        sqlx::query_scalar("SELECT created_at FROM marketing_consents WHERE user_id = $1::uuid")
            .bind(&u)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(created, created2, "created_at kept on update");
    assert_eq!(
        count_of(&db, "marketing_consent_events", "user_id", &u).await,
        2
    );
    let (ip, ua): (Option<String>, Option<String>) =
        sqlx::query_as("SELECT ip, user_agent FROM marketing_consent_events WHERE id = $1::uuid")
            .bind(&e.id)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(
        (ip.as_deref(), ua.as_deref()),
        (Some("203.0.113.9"), Some("ua/1"))
    );

    // suppression: a second add keeps the first row
    let hash = format!("hash-{}", ids::new_string());
    let first = Suppression {
        email_hash: hash.clone(),
        reason: "BOUNCE".into(),
        created_at: Utc::now(),
    };
    s.add_suppression(db.conn(), &first).await.unwrap();
    let again = Suppression {
        reason: "COMPLAINT".into(),
        ..first.clone()
    };
    s.add_suppression(db.conn(), &again).await.unwrap();
    let reason: String =
        sqlx::query_scalar("SELECT reason FROM email_suppressions WHERE email_hash = $1")
            .bind(&hash)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(reason, "BOUNCE");
    assert!(s.is_suppressed(db.conn(), &hash).await.unwrap());
    assert!(!s.is_suppressed(db.conn(), "unknown-hash").await.unwrap());
    let set = s
        .suppressed_among(db.conn(), &[hash.clone(), "zzz".into()])
        .await
        .unwrap();
    assert_eq!(set.len(), 1);
    assert!(set.contains(&hash));
    assert!(s.suppressed_among(db.conn(), &[]).await.unwrap().is_empty());

    // opted_in filters on opt_in
    let on = user(&db).await;
    let (c3, e3) = consent(&on, true, "SETTINGS");
    s.save_consent(db.conn(), &c3, &e3).await.unwrap();
    let got = s
        .opted_in(db.conn(), &[u.clone(), on.clone()])
        .await
        .unwrap();
    assert_eq!(got.len(), 1);
    assert!(got.contains(&on));

    // delete_user_marketing removes consent, events, deliveries of the member
    s.delete_user_marketing(db.conn(), &u).await.unwrap();
    assert!(s.consent(db.conn(), &u).await.unwrap().is_none());
    assert_eq!(
        count_of(&db, "marketing_consent_events", "user_id", &u).await,
        0
    );
    s.delete_user_marketing(db.conn(), "nope").await.unwrap();
}

fn campaign(name: &str) -> Campaign {
    let now = Utc::now();
    Campaign {
        id: ids::new_string(),
        name: name.to_owned(),
        segment: CampaignSegment::AllOptedIn,
        status: CampaignStatus::Draft,
        subject_en: "Hi".into(),
        subject_vi: "Chào".into(),
        preview_en: "p".into(),
        preview_vi: "p".into(),
        body_en: "body".into(),
        body_vi: "nội dung".into(),
        cta_label_en: None,
        cta_label_vi: None,
        cta_url: None,
        scheduled_at: None,
        started_at: None,
        finished_at: None,
        dispatch_job_id: None,
        recipient_count: 0,
        created_by_id: None,
        created_at: now,
        updated_at: now,
    }
}

fn content(name: &str) -> CampaignContentRequest {
    CampaignContentRequest {
        name: name.to_owned(),
        segment: CampaignSegment::Inactive30Days,
        subject_en: "S".into(),
        subject_vi: "S".into(),
        preview_en: String::new(),
        preview_vi: String::new(),
        body_en: "B".into(),
        body_vi: "B".into(),
        cta_label_en: String::new(),
        cta_label_vi: "Go".into(),
        cta_url: String::new(),
    }
}

fn delivery(c: &str, u: &str, status: &str) -> Delivery {
    Delivery {
        id: ids::new_string(),
        campaign_id: c.to_owned(),
        user_id: u.to_owned(),
        locale: "en".into(),
        status: status.to_owned(),
        message_id: None,
        sent_at: None,
        opened_at: None,
        created_at: Utc::now(),
    }
}

#[tokio::test]
async fn campaigns_round_trip_list_update_transition() {
    let Some(db) = db() else { return };
    let s = PgStore;
    let (c1, c2) = (campaign("one"), campaign("two"));
    s.create_campaign(db.conn(), &c1).await.unwrap();
    s.create_campaign(db.conn(), &c2).await.unwrap();
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert_eq!(
        (got.name.as_str(), got.status),
        ("one", CampaignStatus::Draft)
    );
    assert_eq!(got.segment, CampaignSegment::AllOptedIn);
    assert!(got.cta_url.is_none());
    assert!(
        s.find_campaign(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );

    // newest first (ids are time-ordered), after a cursor
    let page = s.list_campaigns(db.conn(), None, 1000).await.unwrap();
    let pos = |id: &str| page.iter().position(|c| c.id == id).unwrap();
    assert!(pos(&c2.id) < pos(&c1.id));
    let after = s
        .list_campaigns(db.conn(), Some(&c2.id), 1000)
        .await
        .unwrap();
    assert!(after.iter().all(|c| c.id < c2.id));
    assert!(after.iter().any(|c| c.id == c1.id));
    assert_eq!(s.list_campaigns(db.conn(), None, 1).await.unwrap().len(), 1);

    // update only while DRAFT; blank call-to-action columns are NULL
    let now = Utc::now();
    assert!(
        s.update_content_if_draft(db.conn(), &c1.id, &content("renamed"), now)
            .await
            .unwrap()
    );
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert_eq!(got.name, "renamed");
    assert_eq!(got.segment, CampaignSegment::Inactive30Days);
    assert!(got.cta_label_en.is_none() && got.cta_url.is_none());
    assert_eq!(got.cta_label_vi.as_deref(), Some("Go"));

    // transition is conditional on `from` and sets the optional columns
    let sched = now + Duration::hours(2);
    let t = Transition {
        to: CampaignStatus::Scheduled,
        scheduled_at: Some(Some(sched)),
        dispatch_job_id: Some(Some("job-1".into())),
        finished_at: None,
        now,
    };
    assert!(
        !s.transition(db.conn(), &c1.id, CampaignStatus::Sending, &t)
            .await
            .unwrap()
    );
    assert!(
        s.transition(db.conn(), &c1.id, CampaignStatus::Draft, &t)
            .await
            .unwrap()
    );
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert_eq!(got.status, CampaignStatus::Scheduled);
    assert_eq!(got.dispatch_job_id.as_deref(), Some("job-1"));
    assert!(got.scheduled_at.is_some());
    assert!(
        !s.update_content_if_draft(db.conn(), &c1.id, &content("nope"), now)
            .await
            .unwrap(),
        "a non-draft is not editable"
    );
    // cancel back to DRAFT clears the schedule and the job
    let back = Transition {
        to: CampaignStatus::Draft,
        scheduled_at: Some(None),
        dispatch_job_id: Some(None),
        finished_at: None,
        now,
    };
    assert!(
        s.transition(db.conn(), &c1.id, CampaignStatus::Scheduled, &back)
            .await
            .unwrap()
    );
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert!(got.scheduled_at.is_none() && got.dispatch_job_id.is_none());

    // start_dispatch: only SCHEDULED / SENDING; started_at keeps its first value
    assert!(!s.start_dispatch(db.conn(), &c1.id, now).await.unwrap());
    let sched_t = Transition {
        to: CampaignStatus::Scheduled,
        scheduled_at: None,
        dispatch_job_id: None,
        finished_at: None,
        now,
    };
    s.transition(db.conn(), &c1.id, CampaignStatus::Draft, &sched_t)
        .await
        .unwrap();
    assert!(s.start_dispatch(db.conn(), &c1.id, now).await.unwrap());
    assert!(
        s.start_dispatch(db.conn(), &c1.id, now + Duration::hours(1))
            .await
            .unwrap(),
        "SENDING may restart (retry)"
    );
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert_eq!(got.status, CampaignStatus::Sending);
    let started = got.started_at.unwrap();
    assert!(
        (started - now).num_seconds().abs() < 2,
        "first started_at kept"
    );

    s.set_recipient_count(db.conn(), &c1.id, 42, now)
        .await
        .unwrap();
    let got = s.find_campaign(db.conn(), &c1.id).await.unwrap().unwrap();
    assert_eq!(got.recipient_count, 42);
}

#[tokio::test]
async fn deliveries_and_stats() {
    let Some(db) = db() else { return };
    let s = PgStore;
    let c = campaign("stats");
    s.create_campaign(db.conn(), &c).await.unwrap();
    let (u1, u2, u3, u4) = (
        user(&db).await,
        user(&db).await,
        user(&db).await,
        user(&db).await,
    );
    // zero without deliveries
    let st = s
        .campaign_stats(db.conn(), std::slice::from_ref(&c.id))
        .await
        .unwrap();
    assert_eq!(st[&c.id].recipients, 0);
    assert_eq!(st[&c.id].opened, 0);

    let d1 = delivery(&c.id, &u1, "QUEUED");
    let d2 = delivery(&c.id, &u2, "QUEUED");
    let d3 = delivery(&c.id, &u3, "QUEUED");
    let d4 = delivery(&c.id, &u4, "QUEUED");
    s.create_deliveries(db.conn(), &[d1.clone(), d2.clone(), d3.clone(), d4.clone()])
        .await
        .unwrap();
    // an existing (campaign, user) pair is skipped
    let dup = delivery(&c.id, &u1, "QUEUED");
    s.create_deliveries(db.conn(), std::slice::from_ref(&dup))
        .await
        .unwrap();
    assert!(s.find_delivery(db.conn(), &dup.id).await.unwrap().is_none());
    assert_eq!(s.count_deliveries(db.conn(), &c.id).await.unwrap(), 4);
    s.create_deliveries(db.conn(), &[]).await.unwrap();

    let mut users = vec![u1.clone(), u2.clone(), u3.clone(), u4.clone()];
    assert_eq!(
        s.queued_delivery_ids(db.conn(), &c.id, &users)
            .await
            .unwrap()
            .len(),
        4
    );

    // settle touches QUEUED only
    s.settle_delivery(db.conn(), &d2.id, "SKIPPED")
        .await
        .unwrap();
    s.settle_delivery(db.conn(), &d3.id, "FAILED")
        .await
        .unwrap();
    s.settle_delivery(db.conn(), &d2.id, "FAILED")
        .await
        .unwrap();
    assert_eq!(
        s.find_delivery(db.conn(), &d2.id)
            .await
            .unwrap()
            .unwrap()
            .status,
        "SKIPPED"
    );
    users.truncate(3);
    let queued = s
        .queued_delivery_ids(db.conn(), &c.id, &users)
        .await
        .unwrap();
    assert_eq!(queued, vec![d1.id.clone()]);
    assert_eq!(s.count_queued(db.conn(), &c.id).await.unwrap(), 2);

    // mark_sent, sent_since excludes the given delivery
    let now = Utc::now();
    let mid = format!("<{}@ses>", ids::new_string());
    s.mark_sent(db.conn(), &d1.id, &mid, "vi", now)
        .await
        .unwrap();
    let got = s.find_delivery(db.conn(), &d1.id).await.unwrap().unwrap();
    assert_eq!(
        (
            got.status.as_str(),
            got.locale.as_str(),
            got.message_id.as_deref()
        ),
        ("SENT", "vi", Some(mid.as_str()))
    );
    let since = now - Duration::days(7);
    assert!(
        s.sent_since(db.conn(), &u1, since, &ids::new_string())
            .await
            .unwrap()
    );
    assert!(!s.sent_since(db.conn(), &u1, since, &d1.id).await.unwrap());
    assert!(
        !s.sent_since(db.conn(), &u1, now + Duration::days(1), &ids::new_string())
            .await
            .unwrap()
    );

    // opening: first one wins, message id maps to the member
    s.mark_opened(db.conn(), &mid, now).await.unwrap();
    s.mark_opened(db.conn(), &mid, now + Duration::hours(1))
        .await
        .unwrap();
    let opened = s
        .find_delivery(db.conn(), &d1.id)
        .await
        .unwrap()
        .unwrap()
        .opened_at;
    assert!((opened.unwrap() - now).num_seconds().abs() < 2);
    assert_eq!(
        s.delivery_user_id(db.conn(), &mid)
            .await
            .unwrap()
            .as_deref(),
        Some(u1.as_str())
    );
    assert!(
        s.delivery_user_id(db.conn(), "none")
            .await
            .unwrap()
            .is_none()
    );

    let st = s
        .campaign_stats(db.conn(), std::slice::from_ref(&c.id))
        .await
        .unwrap();
    let st = &st[&c.id];
    assert_eq!(
        (
            st.recipients,
            st.queued,
            st.sent,
            st.skipped,
            st.failed,
            st.opened
        ),
        (4, 1, 1, 1, 1, 1)
    );
    assert!(s.find_delivery(db.conn(), "nope").await.unwrap().is_none());
}
