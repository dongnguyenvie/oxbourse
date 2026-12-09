//! Shared driver suite (feature `contract`): every driver runs the same cases; the jetstream
//! driver only when `NATS_URL` is set (ENG-441, ENG-442). Each case takes a fresh log and uses
//! its own engine name, so cases do not share subjects. Wired into tests by OXB-2.13.
#![allow(clippy::unwrap_used, clippy::expect_used, missing_docs)]

use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use crate::{Appended, EventLog, EventLogError, Subject};

/// Builds a fresh event log.
pub type Make<'a> =
    &'a (dyn Fn() -> Pin<Box<dyn Future<Output = Box<dyn EventLog>> + Send>> + Sync);

const WAIT: Duration = Duration::from_secs(3);

/// Appends get sequences 1, 2, 3 and a reader from the start returns them in order.
pub async fn append_and_read_in_order(make: Make<'_>, engine: &str) {
    let log = make().await;
    let s = Subject::cmd(engine, 0).unwrap();
    assert_eq!(log.last_seq(&s).await.unwrap(), 0);
    for (i, p) in [b"a", b"b", b"c"].iter().enumerate() {
        let a = log.append(&s, &format!("m{i}"), *p, None).await.unwrap();
        assert_eq!(a, Appended::New(i as u64 + 1));
    }
    assert_eq!(log.last_seq(&s).await.unwrap(), 3);
    let mut r = log.read(&s, 0).await.unwrap();
    for (i, p) in [b"a", b"b", b"c"].iter().enumerate() {
        let rec = tokio::time::timeout(WAIT, r.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert_eq!(rec.seq, i as u64 + 1);
        assert_eq!(rec.msg_id, format!("m{i}"));
        assert_eq!(rec.payload, p.to_vec());
    }
}

/// A reader from a sequence skips what is before it and then follows new appends.
pub async fn read_from_sequence_then_tail(make: Make<'_>, engine: &str) {
    let log = make().await;
    let s = Subject::evt(engine, 1).unwrap();
    for i in 1..=3 {
        log.append(&s, &format!("m{i}"), &[i], None).await.unwrap();
    }
    let mut r = log.read(&s, 3).await.unwrap();
    let rec = tokio::time::timeout(WAIT, r.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(rec.seq, 3);
    log.append(&s, "m4", &[4], None).await.unwrap();
    let rec = tokio::time::timeout(WAIT, r.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!((rec.seq, rec.payload), (4, vec![4]));
}

/// A repeated message id adds nothing and returns the first sequence (EXC-26).
pub async fn duplicate_message_id_is_ignored(make: Make<'_>, engine: &str) {
    let log = make().await;
    let s = Subject::cmd(engine, 0).unwrap();
    assert_eq!(
        log.append(&s, "x", b"1", None).await.unwrap(),
        Appended::New(1)
    );
    assert_eq!(
        log.append(&s, "x", b"2", None).await.unwrap(),
        Appended::Duplicate(1)
    );
    assert_eq!(log.last_seq(&s).await.unwrap(), 1);
}

/// `expect_last` refuses an append after another writer's.
pub async fn expect_last_guards_single_writer(make: Make<'_>, engine: &str) {
    let log = make().await;
    let s = Subject::evt(engine, 0).unwrap();
    assert_eq!(
        log.append(&s, "a", b"", Some(0)).await.unwrap(),
        Appended::New(1)
    );
    assert!(matches!(
        log.append(&s, "b", b"", Some(0)).await,
        Err(EventLogError::WrongLastSequence { expected: 0, .. })
    ));
    assert_eq!(
        log.append(&s, "b", b"", Some(1)).await.unwrap(),
        Appended::New(2)
    );
}

/// Subjects are separate logs, each from sequence 1.
pub async fn subjects_are_isolated(make: Make<'_>, engine: &str) {
    let log = make().await;
    let a = Subject::cmd(engine, 0).unwrap();
    let b = Subject::cmd(engine, 1).unwrap();
    log.append(&a, "1", b"", None).await.unwrap();
    assert_eq!(
        log.append(&b, "1", b"", None).await.unwrap(),
        Appended::New(1)
    );
    assert_eq!(log.last_seq(&a).await.unwrap(), 1);
}

/// Invalid subjects and empty ids are refused.
pub async fn invalid_input_is_refused(make: Make<'_>, engine: &str) {
    let log = make().await;
    assert!(Subject::cmd("Spot.x", 0).is_err());
    assert!(Subject::cmd("", 0).is_err());
    let s = Subject::cmd(engine, 0).unwrap();
    assert!(matches!(
        log.append(&s, "", b"", None).await,
        Err(EventLogError::EmptyMessageId)
    ));
}
