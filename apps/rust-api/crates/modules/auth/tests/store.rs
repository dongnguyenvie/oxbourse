//! `PgStore` (sessions, consents, identities) on a Postgres migrated by `oxb_bin_cli migrate`
//! (RB-3.10, ENG-593): `TEST_DATABASE_URL`; skipped when it is not set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use chrono::{DateTime, Duration, Utc};
use oxb_kernel_core::ids;
use oxb_kernel_db::{ConstraintKind, Db};
use oxb_kernel_testkit::{count_of, db, email, seed_session, seed_user};
use oxb_mod_auth::app::Repository;
use oxb_mod_auth::domain::{Consent, Identity, Session};
use oxb_mod_auth::infra::PgStore;

fn session(user_id: &str, device: &str, hash: &str, used: DateTime<Utc>) -> Session {
    Session {
        id: ids::new_string(),
        user_id: user_id.to_owned(),
        device_id: device.to_owned(),
        device_name: Some("Phone".into()),
        platform: "IOS".into(),
        app_version: Some("1.0.0".into()),
        refresh_token_hash: hash.to_owned(),
        previous_refresh_token_hash: None,
        expires_at: Utc::now() + Duration::days(30),
        last_used_at: used,
        revoked_at: None,
        ip: Some("203.0.113.9".into()),
        user_agent: Some("tests".into()),
        created_at: used,
        updated_at: used,
    }
}

fn identity(
    user_id: &str,
    provider: &str,
    subject: &str,
    mail: Option<&str>,
    ok: bool,
) -> Identity {
    Identity {
        id: ids::new_string(),
        user_id: user_id.to_owned(),
        provider: provider.to_owned(),
        provider_user_id: subject.to_owned(),
        email: mail.map(str::to_owned),
        email_verified: ok,
        refresh_token_enc: None,
        client_id: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
}

fn h() -> String {
    ids::new_string()
}

async fn member(db: &Db) -> String {
    seed_user(db, &email("auth-store")).await
}

#[tokio::test]
async fn create_session_cap() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, member(&db).await);
    let now = Utc::now();
    // The same device again replaces its row (the old id comes back as deleted).
    let first = session(&u, "dev-a", &h(), now - Duration::hours(3));
    assert!(
        s.create_session(db.conn(), &first, 3)
            .await
            .unwrap()
            .is_empty()
    );
    let again = session(&u, "dev-a", &h(), now - Duration::hours(2));
    let gone = s.create_session(db.conn(), &again, 3).await.unwrap();
    assert_eq!(gone, vec![first.id.clone()]);
    assert!(
        s.find_session(db.conn(), &first.id)
            .await
            .unwrap()
            .is_none()
    );
    // Beyond max_sessions (2: one live row is kept, the new one is the second) the oldest live ones are revoked, not deleted.
    let b = session(&u, "dev-b", &h(), now - Duration::hours(1));
    let c = session(&u, "dev-c", &h(), now);
    s.create_session(db.conn(), &b, 2).await.unwrap();
    let revoked = s.create_session(db.conn(), &c, 2).await.unwrap();
    assert_eq!(revoked, vec![again.id.clone()]);
    let old = s.find_session(db.conn(), &again.id).await.unwrap().unwrap();
    assert!(old.revoked_at.is_some());
    let live = s.list_active_sessions(db.conn(), &u, now).await.unwrap();
    assert_eq!(
        live.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
        vec![c.id.as_str(), b.id.as_str()],
        "most recently used first"
    );
}

#[tokio::test]
async fn session_lookups() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, member(&db).await);
    let row = session(&u, "dev-a", &h(), Utc::now());
    s.create_session(db.conn(), &row, 5).await.unwrap();
    let by_hash = s
        .find_session_by_refresh_hash(db.conn(), &row.refresh_token_hash)
        .await
        .unwrap();
    assert_eq!(by_hash.unwrap().id, row.id);
    assert!(
        s.find_session(db.conn(), "not-a-uuid")
            .await
            .unwrap()
            .is_none()
    );
    assert!(
        s.find_live_session(db.conn(), &row.id, Utc::now())
            .await
            .unwrap()
            .is_some()
    );
    // Expired at `now` far ahead; revoked afterwards.
    let later = Utc::now() + Duration::days(31);
    assert!(
        s.find_live_session(db.conn(), &row.id, later)
            .await
            .unwrap()
            .is_none()
    );
    s.revoke_session(db.conn(), &row.id, Utc::now())
        .await
        .unwrap();
    assert!(
        s.find_live_session(db.conn(), &row.id, Utc::now())
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn rotate_session_once() {
    let Some(db) = db() else { return };
    let (s, u) = (PgStore, member(&db).await);
    let row = session(&u, "dev-a", &h(), Utc::now());
    s.create_session(db.conn(), &row, 5).await.unwrap();
    let old = row.refresh_token_hash.clone();
    let mut next = row.clone();
    next.refresh_token_hash = h();
    assert!(s.rotate_session(db.conn(), &next, &old).await.unwrap());
    let stored = s.find_session(db.conn(), &row.id).await.unwrap().unwrap();
    assert_eq!(stored.refresh_token_hash, next.refresh_token_hash);
    assert_eq!(
        stored.previous_refresh_token_hash.as_deref(),
        Some(old.as_str())
    );
    // A second rotation presenting the old hash changes nothing.
    let mut third = row.clone();
    third.refresh_token_hash = h();
    assert!(!s.rotate_session(db.conn(), &third, &old).await.unwrap());
    let stored = s.find_session(db.conn(), &row.id).await.unwrap().unwrap();
    assert_eq!(stored.refresh_token_hash, next.refresh_token_hash);
}

#[tokio::test]
async fn revoke_sessions() {
    let Some(db) = db() else { return };
    let (s, u, other) = (PgStore, member(&db).await, member(&db).await);
    let mine = seed_session(&db, &u, "d1", &h(), Utc::now()).await;
    let mine2 = seed_session(&db, &u, "d2", &h(), Utc::now()).await;
    let theirs = seed_session(&db, &other, "d1", &h(), Utc::now()).await;
    let now = Utc::now();
    // Another member's session is left alone.
    assert!(
        !s.revoke_own_session(db.conn(), &u, &theirs, now)
            .await
            .unwrap()
    );
    assert!(
        s.find_live_session(db.conn(), &theirs, now)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        s.revoke_own_session(db.conn(), &u, &mine, now)
            .await
            .unwrap()
    );
    assert!(
        !s.revoke_own_session(db.conn(), &u, &mine, now)
            .await
            .unwrap(),
        "already revoked"
    );
    // revoke_all returns the ids that were live.
    let all = s.revoke_all_sessions(db.conn(), &u, now).await.unwrap();
    assert_eq!(all, vec![mine2.clone()]);
    assert!(
        s.revoke_all_sessions(db.conn(), &u, now)
            .await
            .unwrap()
            .is_empty()
    );
    assert!(
        s.find_live_session(db.conn(), &theirs, now)
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn consents_and_devices() {
    let Some(db) = db() else { return };
    let (s, a, b) = (PgStore, member(&db).await, member(&db).await);
    assert!(!s.has_consent(db.conn(), &a, "TERMS", "v1").await.unwrap());
    let row = |doc: &str, ver: &str| Consent {
        id: ids::new_string(),
        user_id: a.clone(),
        document: doc.into(),
        version: ver.into(),
        accepted_at: Utc::now(),
        ip: None,
        user_agent: None,
        platform: Some("IOS".into()),
        app_version: None,
        created_at: Utc::now(),
    };
    s.create_consents(db.conn(), &[row("TERMS", "v1"), row("PRIVACY", "v2")])
        .await
        .unwrap();
    assert!(s.has_consent(db.conn(), &a, "TERMS", "v1").await.unwrap());
    assert!(
        !s.has_consent(db.conn(), &a, "TERMS", "v2").await.unwrap(),
        "per version"
    );
    assert!(
        !s.has_consent(db.conn(), &a, "PRIVACY", "v1").await.unwrap(),
        "per document"
    );
    assert!(
        !s.has_consent(db.conn(), &b, "TERMS", "v1").await.unwrap(),
        "per member"
    );
}

#[tokio::test]
async fn identities() {
    let Some(db) = db() else { return };
    let (s, a, b) = (PgStore, member(&db).await, member(&db).await);
    let subject = h();
    let g = identity(&a, "GOOGLE", &subject, Some(&email("g")), true);
    s.create_identity(db.conn(), &g).await.unwrap();
    let found = s
        .find_identity(db.conn(), "GOOGLE", &subject)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, g.id);
    assert!(
        s.find_identity(db.conn(), "EMAIL", &subject)
            .await
            .unwrap()
            .is_none()
    );
    // A taken provider subject is a unique violation.
    let dup = identity(&b, "GOOGLE", &subject, None, true);
    let err = s.create_identity(db.conn(), &dup).await.unwrap_err();
    assert_eq!(
        err.constraint_kind(),
        Some(ConstraintKind::Unique),
        "{err:?}"
    );
    // find_identity_by_verified_email skips unverified rows.
    let (verified, unverified) = (email("v"), email("u"));
    s.create_identity(
        db.conn(),
        &identity(&a, "EMAIL", &h(), Some(&verified), true),
    )
    .await
    .unwrap();
    s.create_identity(
        db.conn(),
        &identity(&b, "EMAIL", &h(), Some(&unverified), false),
    )
    .await
    .unwrap();
    assert!(
        s.find_identity_by_verified_email(db.conn(), &verified)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        s.find_identity_by_verified_email(db.conn(), &unverified)
            .await
            .unwrap()
            .is_none()
    );
    // Listing is oldest first; delete removes one.
    let listed = s.list_identities(db.conn(), &a).await.unwrap();
    assert_eq!(listed.len(), 2);
    s.delete_identity(db.conn(), &g.id).await.unwrap();
    assert_eq!(s.list_identities(db.conn(), &a).await.unwrap().len(), 1);
}

#[tokio::test]
async fn contact_identities() {
    let Some(db) = db() else { return };
    let (s, a, b) = (PgStore, member(&db).await, member(&db).await);
    let now = Utc::now();
    let (e1, e2) = (email("c1"), email("c2"));
    // First set: no previous address; second set returns the one it replaced.
    assert_eq!(
        s.set_email_identity(db.conn(), &a, &e1, now).await.unwrap(),
        ""
    );
    assert_eq!(
        s.set_email_identity(db.conn(), &a, &e2, now).await.unwrap(),
        e1
    );
    assert!(s.email_taken(db.conn(), &b, &e2).await.unwrap());
    assert!(
        !s.email_taken(db.conn(), &a, &e2).await.unwrap(),
        "own address is not taken"
    );
}

#[tokio::test]
async fn purge_member_deletes_rows() {
    let Some(db) = db() else { return };
    let (s, a, b) = (PgStore, member(&db).await, member(&db).await);
    for u in [&a, &b] {
        seed_session(&db, u, "d", &h(), Utc::now()).await;
        s.create_identity(db.conn(), &identity(u, "EMAIL", &h(), None, true))
            .await
            .unwrap();
        s.create_consents(
            db.conn(),
            &[Consent {
                id: ids::new_string(),
                user_id: u.clone(),
                document: "TERMS".into(),
                version: "v1".into(),
                accepted_at: Utc::now(),
                ip: None,
                user_agent: None,
                platform: None,
                app_version: None,
                created_at: Utc::now(),
            }],
        )
        .await
        .unwrap();
    }
    s.purge_member(db.conn(), &a).await.unwrap();
    for table in ["sessions", "identities", "consents"] {
        assert_eq!(
            count_of(&db, table, "user_id", &a).await,
            0,
            "{table} of the purged member"
        );
        assert_eq!(
            count_of(&db, table, "user_id", &b).await,
            1,
            "{table} of another member"
        );
    }
}

#[tokio::test]
async fn first_platforms_is_the_oldest_session() {
    let Some(db) = db() else { return };
    let (s, a, b, none) = (
        PgStore,
        member(&db).await,
        member(&db).await,
        member(&db).await,
    );
    let at = |days: i64| Utc::now() - Duration::days(days);
    let row = |user: &str, platform: &str, created: i64| {
        let mut r = session(user, &h(), &h(), at(created));
        r.platform = platform.to_owned();
        r
    };
    // `a` signed in on android first, then ios; `b` only on web.
    for r in [row(&a, "ios", 1), row(&a, "android", 5), row(&b, "web", 3)] {
        s.create_session(db.conn(), &r, 10).await.unwrap();
    }
    let ids = vec![a.clone(), b.clone(), none.clone(), "not-a-uuid".to_owned()];
    let got: std::collections::HashMap<String, String> =
        oxb_mod_auth::infra::platforms::first_platforms(db.conn(), &ids)
            .await
            .unwrap()
            .into_iter()
            .collect();
    assert_eq!(got.get(&a).map(String::as_str), Some("android"));
    assert_eq!(got.get(&b).map(String::as_str), Some("web"));
    // a member without a session and an invalid id are missing
    assert_eq!(got.len(), 2);
    assert!(
        oxb_mod_auth::infra::platforms::first_platforms(db.conn(), &[])
            .await
            .unwrap()
            .is_empty()
    );
}

#[tokio::test]
async fn passwords_and_verifying_an_identity() {
    // ACC-196, ACC-203: one hash per member, upserted, removed, purged with the member.
    let Some(db) = db() else { return };
    let (s, a) = (PgStore, member(&db).await);
    assert!(s.find_password_hash(db.conn(), &a).await.unwrap().is_none());
    assert!(
        s.find_password_hash(db.conn(), "not-a-uuid")
            .await
            .unwrap()
            .is_none()
    );
    let now = Utc::now();
    s.set_password_hash(db.conn(), &a, "$argon2id$one", now)
        .await
        .unwrap();
    s.set_password_hash(db.conn(), &a, "$argon2id$two", now)
        .await
        .unwrap();
    assert_eq!(
        s.find_password_hash(db.conn(), &a)
            .await
            .unwrap()
            .as_deref(),
        Some("$argon2id$two")
    );
    assert!(s.delete_password_hash(db.conn(), &a).await.unwrap());
    assert!(!s.delete_password_hash(db.conn(), &a).await.unwrap());
    // an unverified EMAIL identity becomes verified
    let mail = email("pw");
    let i = identity(&a, "EMAIL", &mail, Some(&mail), false);
    s.create_identity(db.conn(), &i).await.unwrap();
    s.mark_identity_verified(db.conn(), &i.id, now)
        .await
        .unwrap();
    let found = s
        .find_identity_by_verified_email(db.conn(), &mail)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, i.id);
    // the purge removes the password row too
    s.set_password_hash(db.conn(), &a, "$argon2id$three", now)
        .await
        .unwrap();
    s.purge_member(db.conn(), &a).await.unwrap();
    assert!(s.find_password_hash(db.conn(), &a).await.unwrap().is_none());
}
