//! The chats repository on Postgres (`TEST_DATABASE_URL`, skipped when unset), RB-7.9.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::Utc;
use oxb_kernel_core::ids;
use oxb_kernel_db::Db;
use oxb_kernel_testkit::{db, email, seed_user};
use oxb_mod_chats::app::{MessageQuery, Repository};
use oxb_mod_chats::domain::{Message, UNREAD_COUNT_CAP, ordered_pair};
use oxb_mod_chats::infra::PgChats;

/// Two members and their conversation: (low, high, conversation id).
async fn pair(db: &Db) -> (String, String, String) {
    let a = seed_user(db, &email("ch")).await;
    let b = seed_user(db, &email("ch")).await;
    let (lo, hi) = ordered_pair(&a, &b);
    let (lo, hi) = (lo.to_string(), hi.to_string());
    let (cid, created) = PgChats
        .open_for_pair(db.conn(), &ids::new_string(), &lo, &hi, Utc::now())
        .await
        .unwrap();
    assert!(created);
    (lo, hi, cid)
}

fn text(cid: &str, sender: &str, client: &str) -> Message {
    Message {
        id: ids::new_string(),
        conversation_id: cid.into(),
        sender_id: sender.into(),
        kind: "TEXT".into(),
        text: Some("hi".into()),
        photo_file_id: None,
        photo_key: None,
        photo_bucket: None,
        photo_status: None,
        client_message_id: client.into(),
        created_at: Utc::now(),
        deleted_at: None,
        unsent_at: None,
        scrubbed_at: None,
    }
}

#[tokio::test]
async fn open_for_pair_is_idempotent_and_adds_both_members() {
    let Some(db) = db() else { return };
    let (lo, hi, cid) = pair(&db).await;
    let (again, created) = PgChats
        .open_for_pair(db.conn(), &ids::new_string(), &lo, &hi, Utc::now())
        .await
        .unwrap();
    assert_eq!((again.as_str(), created), (cid.as_str(), false));
    let row = PgChats
        .conversation(db.conn(), &cid)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(row.members.len(), 2);
    assert_eq!(
        PgChats
            .conversation_id_of_pair(db.conn(), &lo, &hi)
            .await
            .unwrap(),
        Some(cid.clone())
    );
    assert!(
        PgChats
            .member(db.conn(), &cid, &lo)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        PgChats
            .member(db.conn(), &cid, &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        PgChats
            .conversation(db.conn(), &ids::new_string())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn create_message_dedupes_by_client_id_and_bumps_the_conversation() {
    let Some(db) = db() else { return };
    let (lo, _hi, cid) = pair(&db).await;
    let m = text(&cid, &lo, "c-1");
    assert!(PgChats.create_message(db.conn(), &m, true).await.unwrap());
    let dup = text(&cid, &lo, "c-1");
    assert!(!PgChats.create_message(db.conn(), &dup, true).await.unwrap());
    let row = PgChats
        .conversation(db.conn(), &cid)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        row.conversation.last_message_id.as_deref(),
        Some(m.id.as_str())
    );
    let by_client = PgChats
        .message_by_client_id(db.conn(), &lo, "c-1")
        .await
        .unwrap()
        .unwrap();
    assert_eq!(by_client.id, m.id);
    assert_eq!(
        PgChats
            .message(db.conn(), &m.id)
            .await
            .unwrap()
            .unwrap()
            .text
            .as_deref(),
        Some("hi")
    );
    // no bump: the conversation keeps its last message
    let quiet = text(&cid, &lo, "c-2");
    assert!(
        PgChats
            .create_message(db.conn(), &quiet, false)
            .await
            .unwrap()
    );
    let row = PgChats
        .conversation(db.conn(), &cid)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        row.conversation.last_message_id.as_deref(),
        Some(m.id.as_str())
    );
}

#[tokio::test]
async fn list_messages_pages_before_and_after_and_last_messages() {
    let Some(db) = db() else { return };
    let (lo, hi, cid) = pair(&db).await;
    let mut ids_in_order = vec![];
    for i in 0..4 {
        let m = text(&cid, &lo, &format!("p-{i}"));
        PgChats.create_message(db.conn(), &m, true).await.unwrap();
        ids_in_order.push(m.id);
    }
    let q = |before: Option<String>, after: Option<String>, limit| MessageQuery {
        conversation_id: cid.clone(),
        viewer_id: hi.clone(),
        before,
        after,
        limit,
    };
    let newest = PgChats
        .list_messages(db.conn(), &q(None, None, 2))
        .await
        .unwrap();
    assert_eq!(
        newest.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
        vec![ids_in_order[3].clone(), ids_in_order[2].clone()]
    );
    let older = PgChats
        .list_messages(db.conn(), &q(Some(ids_in_order[2].clone()), None, 10))
        .await
        .unwrap();
    assert_eq!(older.len(), 2);
    assert_eq!(older[0].id, ids_in_order[1]);
    let newer = PgChats
        .list_messages(db.conn(), &q(None, Some(ids_in_order[1].clone()), 10))
        .await
        .unwrap();
    assert_eq!(newer[0].id, ids_in_order[2], "after: oldest first");
    let last = PgChats.last_messages(db.conn(), &cid, 1).await.unwrap();
    assert_eq!(last[0].id, ids_in_order[3]);
    let by_id = PgChats
        .messages_by_id(db.conn(), &ids_in_order[..2])
        .await
        .unwrap();
    assert_eq!(by_id.len(), 2);
}

#[tokio::test]
async fn pending_photo_is_hidden_from_the_recipient_only() {
    let Some(db) = db() else { return };
    let (lo, hi, cid) = pair(&db).await;
    let mut m = text(&cid, &lo, "ph-1");
    m.kind = "PHOTO".into();
    m.text = None;
    m.photo_file_id = Some(ids::new_string());
    m.photo_key = Some("k".into());
    m.photo_bucket = Some("b".into());
    m.photo_status = Some("PENDING".into());
    PgChats.create_message(db.conn(), &m, true).await.unwrap();
    assert!(
        PgChats
            .visible_message(db.conn(), &cid, &m.id, &lo)
            .await
            .unwrap(),
        "sender sees it"
    );
    assert!(
        !PgChats
            .visible_message(db.conn(), &cid, &m.id, &hi)
            .await
            .unwrap()
    );
    let t = text(&cid, &lo, "t-1");
    PgChats.create_message(db.conn(), &t, true).await.unwrap();
    assert!(
        PgChats
            .visible_message(db.conn(), &cid, &t.id, &hi)
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn unsent_is_marked_once_and_read_only_advances() {
    let Some(db) = db() else { return };
    let (lo, hi, cid) = pair(&db).await;
    let (m1, m2) = (text(&cid, &lo, "u-1"), text(&cid, &lo, "u-2"));
    PgChats.create_message(db.conn(), &m1, true).await.unwrap();
    PgChats.create_message(db.conn(), &m2, true).await.unwrap();
    let t1 = Utc::now();
    let u = PgChats
        .mark_unsent(db.conn(), &m1.id, t1)
        .await
        .unwrap()
        .unwrap();
    let first_at = u.unsent_at.unwrap();
    let again = PgChats
        .mark_unsent(db.conn(), &m1.id, t1 + chrono::Duration::hours(1))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        again.unsent_at.unwrap(),
        first_at,
        "COALESCE keeps the first instant"
    );

    // unread count of the recipient, then read advances monotonically
    let unread = PgChats.unread_rows(db.conn(), &hi, None).await.unwrap();
    let mine = unread.iter().find(|r| r.conversation_id == cid).unwrap();
    assert_eq!(
        (mine.sender_id.as_str(), mine.count > 0),
        (lo.as_str(), true)
    );
    assert!(
        PgChats
            .advance_read(db.conn(), &cid, &hi, &m2.id, Utc::now())
            .await
            .unwrap()
    );
    assert!(
        !PgChats
            .advance_read(db.conn(), &cid, &hi, &m1.id, Utc::now())
            .await
            .unwrap()
    );
    let mem = PgChats.member(db.conn(), &cid, &hi).await.unwrap().unwrap();
    assert_eq!(mem.last_read_message_id.as_deref(), Some(m2.id.as_str()));
    let after = PgChats
        .unread_rows(db.conn(), &hi, Some(std::slice::from_ref(&cid)))
        .await
        .unwrap();
    assert!(
        after
            .iter()
            .all(|r| r.conversation_id != cid || r.count == 0)
    );
}

#[tokio::test]
async fn list_conversations_orders_by_activity_and_pages() {
    let Some(db) = db() else { return };
    let me = seed_user(&db, &email("ch")).await;
    let mut cids = vec![];
    for _ in 0..3 {
        let other = seed_user(&db, &email("ch")).await;
        let (lo, hi) = ordered_pair(&me, &other);
        let (cid, _) = PgChats
            .open_for_pair(db.conn(), &ids::new_string(), lo, hi, Utc::now())
            .await
            .unwrap();
        // only a conversation with a message is listed (CHA-21)
        let m = text(&cid, &me, &ids::new_string());
        assert!(PgChats.create_message(db.conn(), &m, true).await.unwrap());
        cids.push(cid);
    }
    let all = PgChats
        .list_conversations(db.conn(), &me, None, 10)
        .await
        .unwrap();
    assert_eq!(all.len(), 3);
    let page = PgChats
        .list_conversations(db.conn(), &me, None, 2)
        .await
        .unwrap();
    assert_eq!(page.len(), 2);
    let last = &page[1].conversation;
    let rest = PgChats
        .list_conversations(
            db.conn(),
            &me,
            Some((last.last_message_at.unwrap(), last.id.clone())),
            10,
        )
        .await
        .unwrap();
    assert_eq!(rest.len(), 1);
}

#[tokio::test]
async fn unread_counts_stop_at_the_cap_and_start_at_the_read_mark() {
    // CHA-20: a conversation counts at most UNREAD_COUNT_CAP unread messages (clients show 99+).
    let Some(db) = db() else { return };
    let (lo, hi, cid) = pair(&db).await;
    let mut sent = vec![];
    for i in 0..(UNREAD_COUNT_CAP + 5) {
        let m = text(&cid, &lo, &format!("cap-{i}"));
        PgChats.create_message(db.conn(), &m, true).await.unwrap();
        sent.push(m.id);
    }
    // my own message is never unread for me
    let mine = text(&cid, &hi, "cap-mine");
    PgChats
        .create_message(db.conn(), &mine, true)
        .await
        .unwrap();
    let count = |rows: Vec<oxb_mod_chats::app::UnreadRow>| {
        rows.iter()
            .filter(|r| r.conversation_id == cid)
            .map(|r| (r.sender_id.clone(), r.count))
            .collect::<Vec<_>>()
    };
    let all = PgChats.unread_rows(db.conn(), &hi, None).await.unwrap();
    assert_eq!(count(all), vec![(lo.clone(), UNREAD_COUNT_CAP)]);
    let page = PgChats
        .unread_rows(db.conn(), &hi, Some(std::slice::from_ref(&cid)))
        .await
        .unwrap();
    assert_eq!(count(page), vec![(lo.clone(), UNREAD_COUNT_CAP)]);
    // read up to the 100th: 5 left
    let mark = &sent[(UNREAD_COUNT_CAP - 1) as usize];
    assert!(
        PgChats
            .advance_read(db.conn(), &cid, &hi, mark, Utc::now())
            .await
            .unwrap()
    );
    let left = PgChats.unread_rows(db.conn(), &hi, None).await.unwrap();
    assert_eq!(count(left), vec![(lo.clone(), 5)]);
    // the other side counts only the one message from the other member, never its own
    let none = PgChats.unread_rows(db.conn(), &lo, None).await.unwrap();
    assert_eq!(count(none), vec![(hi.clone(), 1)]);
}
