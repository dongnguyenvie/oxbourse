//! The use cases that open a transaction, on `TEST_DATABASE_URL` with the in-memory fakes of
//! `harness` (ENG-440); skipped when it is not set.

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod harness;

mod accept_consent {
    use crate::harness::Harness;
    use oxb_mod_auth::app::LegalVersions;
    use oxb_mod_auth_port::ClientMeta;

    fn pair(t: &str, p: &str) -> LegalVersions {
        LegalVersions {
            terms: t.into(),
            privacy: p.into(),
        }
    }

    #[tokio::test]
    async fn accept_consent_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let meta = ClientMeta {
            ip: "1.1.1.1".into(),
            user_agent: "ua".into(),
        };
        let e = h
            .cases
            .accept_consent("u1", &pair("t0", "p1"), &meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (403, "CONSENT_OUTDATED"));
        assert!(h.repo.consents.lock().unwrap().is_empty());
        h.cases
            .accept_consent("u1", &pair("t1", "p1"), &meta)
            .await
            .unwrap();
        let mut rows: Vec<(String, String, Option<String>)> = h
            .repo
            .consents
            .lock()
            .unwrap()
            .iter()
            .map(|c| (c.document.clone(), c.version.clone(), c.ip.clone()))
            .collect();
        rows.sort();
        assert_eq!(
            rows,
            vec![
                (
                    "PRIVACY".to_owned(),
                    "p1".to_owned(),
                    Some("1.1.1.1".to_owned())
                ),
                (
                    "TERMS".to_owned(),
                    "t1".to_owned(),
                    Some("1.1.1.1".to_owned())
                ),
            ]
        );
    }
}

mod accounts {
    use crate::harness::{Harness, member, sign_in_ctx};
    use chrono::Utc;
    use oxb_mod_auth::domain::consent_cache_key;

    #[tokio::test]
    async fn start_session_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let a = h.accounts();
        let ctx = sign_in_ctx("d1");
        let e = a
            .start_session("u1", &ctx.device, &ctx.meta)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (401, "SESSION_REVOKED"));
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        let p = a.start_session("u1", &ctx.device, &ctx.meta).await.unwrap();
        assert!(p.needs_consent);
        assert!(!p.is_new_user);
        assert_eq!(p.user.id, "u1");
        assert_eq!(h.repo.sessions.lock().unwrap().len(), 1);
        // with the current pair on record the member needs no consent
        for doc in ["TERMS", "PRIVACY"] {
            let v = if doc == "TERMS" { "t1" } else { "p1" };
            h.repo
                .consents
                .lock()
                .unwrap()
                .push(oxb_mod_auth::domain::Consent {
                    id: doc.into(),
                    user_id: "u1".into(),
                    document: doc.into(),
                    version: v.into(),
                    accepted_at: Utc::now(),
                    ip: None,
                    user_agent: None,
                    platform: None,
                    app_version: None,
                    created_at: Utc::now(),
                });
        }
        let _ = consent_cache_key("u1", "t1", "p1");
        let p = a.start_session("u1", &ctx.device, &ctx.meta).await.unwrap();
        assert!(!p.needs_consent);
    }
}

mod publish_signed_out {
    use crate::harness::Harness;
    use oxb_mod_auth_port::SignedOut;
    use std::time::Duration;

    #[tokio::test]
    async fn publish_signed_out_commits_or_rolls_back() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let event = SignedOut {
            user_id: "u1".into(),
            device_id: "d1".into(),
            session_id: "s1".into(),
        };
        let mut tx = h.db.begin().await.unwrap();
        h.cases.publish_signed_out(&mut tx, &event).await.unwrap();
        tx.rollback().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(h.events.topics().is_empty());
        let mut tx = h.db.begin().await.unwrap();
        h.cases.publish_signed_out(&mut tx, &event).await.unwrap();
        tx.commit().await.unwrap();
        h.until("one event", || h.events.topics() == vec!["auth.signedOut"])
            .await;
        assert_eq!(h.events.0.lock().unwrap()[0].1["userId"], "u1");
    }
}

mod publish_signed_out_everywhere {
    use crate::harness::Harness;
    use oxb_mod_auth_port::SignedOutEverywhere;
    use std::time::Duration;

    #[tokio::test]
    async fn publish_signed_out_everywhere_commits_or_rolls_back() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let event = SignedOutEverywhere {
            user_id: "u1".into(),
        };
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_signed_out_everywhere(&mut tx, &event)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(h.events.topics().is_empty());
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .publish_signed_out_everywhere(&mut tx, &event)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        h.until("one event", || {
            h.events.topics() == vec!["auth.signedOutEverywhere"]
        })
        .await;
        assert_eq!(h.events.0.lock().unwrap()[0].1["userId"], "u1");
    }
}

mod publish_signed_up {
    use crate::harness::Harness;
    use oxb_mod_auth_port::SignedUp;
    use std::time::Duration;

    #[tokio::test]
    async fn publish_signed_up_commits_or_rolls_back() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let event = SignedUp {
            user_id: "u1".into(),
            method: "EMAIL".into(),
        };
        let mut tx = h.db.begin().await.unwrap();
        h.cases.publish_signed_up(&mut tx, &event).await.unwrap();
        tx.rollback().await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(h.events.topics().is_empty());
        let mut tx = h.db.begin().await.unwrap();
        h.cases.publish_signed_up(&mut tx, &event).await.unwrap();
        tx.commit().await.unwrap();
        h.until("one event", || h.events.topics() == vec!["auth.signedUp"])
            .await;
        let e = h.events.0.lock().unwrap()[0].1.clone();
        assert_eq!(
            (e["userId"].as_str(), e["method"].as_str()),
            (Some("u1"), Some("EMAIL"))
        );
    }
}

mod revoke_session {
    use crate::harness::{Harness, session_row};
    use oxb_infra_cache::Cache;
    use oxb_mod_auth::domain::session_cache_key;
    use std::time::Duration;

    async fn cached(h: &Harness, id: &str) {
        h.cache
            .set(&session_cache_key(id), b"x", Duration::from_secs(60))
            .await
            .unwrap();
    }

    async fn is_cached(h: &Harness, id: &str) -> bool {
        h.cache.get(&session_cache_key(id)).await.unwrap().is_some()
    }

    #[tokio::test]
    async fn revoke_session_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        h.repo
            .sessions
            .lock()
            .unwrap()
            .push(session_row(&h, "s1", "u1", "d1", "t1"));
        cached(&h, "s1").await;
        // another member's session: false, nothing changes, no event
        assert!(!h.cases.revoke_session("u2", "s1").await.unwrap());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(h.repo.sessions.lock().unwrap()[0].revoked_at.is_none());
        assert!(h.events.topics().is_empty());
        // the owner revokes it once
        assert!(h.cases.revoke_session("u1", "s1").await.unwrap());
        h.until("auth.signedOut", || {
            h.events.topics() == vec!["auth.signedOut"]
        })
        .await;
        assert!(h.repo.sessions.lock().unwrap()[0].revoked_at.is_some());
        assert!(!is_cached(&h, "s1").await);
        assert!(!h.cases.revoke_session("u1", "s1").await.unwrap());
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(h.events.topics().len(), 1);
    }
}

mod session_issuer {
    use crate::harness::{Harness, sign_in_ctx};
    use oxb_infra_cache::Cache;
    use oxb_mod_auth::domain::session_cache_key;

    #[tokio::test]
    async fn create_session_forgets() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let ctx = sign_in_ctx("d1");
        let mut ids = vec![];
        for _ in 0..5 {
            let mut tx = h.db.begin().await.unwrap();
            h.cases
                .create_session(&mut tx, "u1", &ctx.device, &ctx.meta)
                .await
                .unwrap();
            tx.commit().await.unwrap();
            h.clock.advance(std::time::Duration::from_secs(1));
            ids.push(h.repo.sessions.lock().unwrap().last().unwrap().id.clone());
        }
        for id in &ids {
            h.cache
                .set(
                    &session_cache_key(id),
                    b"x",
                    std::time::Duration::from_secs(60),
                )
                .await
                .unwrap();
        }
        // a rolled back sixth session drops nothing from the cache
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .create_session(&mut tx, "u1", &ctx.device, &ctx.meta)
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert!(
            h.cache
                .get(&session_cache_key(&ids[0]))
                .await
                .unwrap()
                .is_some()
        );
        // a committed one revokes the oldest (limit 5) and forgets its cached check
        // the fake repository is not transactional: undo the rolled back sixth session
        {
            let mut all = h.repo.sessions.lock().unwrap();
            all.retain(|s| ids.contains(&s.id));
            all.iter_mut().for_each(|s| s.revoked_at = None);
        }
        let mut tx = h.db.begin().await.unwrap();
        h.cases
            .create_session(&mut tx, "u1", &ctx.device, &ctx.meta)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        let cache = h.cache.clone();
        let key = session_cache_key(&ids[0]);
        for _ in 0..200 {
            if cache.get(&key).await.unwrap().is_none() {
                break;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        assert!(cache.get(&key).await.unwrap().is_none());
        assert!(
            cache
                .get(&session_cache_key(&ids[1]))
                .await
                .unwrap()
                .is_some()
        );
    }
}

mod sign_in {
    use crate::harness::{Harness, member, sign_in_ctx};
    use chrono::Utc;
    use oxb_kernel_core::enums::AuthProvider;
    use oxb_mod_auth::app::VerifiedSignIn;
    use oxb_mod_auth::domain::Identity;
    use oxb_mod_auth_port::SIGNED_UP;
    use std::sync::atomic::Ordering;

    fn email(addr: &str) -> VerifiedSignIn {
        VerifiedSignIn {
            provider: AuthProvider::Email,
            subject: addr.into(),
            email: Some(addr.into()),
            email_verified: true,
            name: None,
            password_hash: None,
        }
    }

    fn identity(user: &str, provider: &str, subject: &str, mail: &str) -> Identity {
        let now = Utc::now();
        Identity {
            id: format!("i-{user}-{provider}"),
            user_id: user.into(),
            provider: provider.into(),
            provider_user_id: subject.into(),
            email: Some(mail.into()),
            email_verified: true,
            refresh_token_enc: None,
            client_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    #[tokio::test]
    async fn sign_up() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let ctx = sign_in_ctx("d1");
        let p = h.cases.sign_in(&email("a@x.io"), &ctx).await.unwrap();
        assert!(p.is_new_user);
        assert!(!p.needs_consent);
        let rows = h.members.rows.lock().unwrap().clone();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].status, "ONBOARDING");
        assert_eq!(rows[0].email, "a@x.io");
        assert_eq!(p.user.id, rows[0].id);
        let ids = h.repo.identities.lock().unwrap().clone();
        assert_eq!(ids.len(), 1);
        assert_eq!(
            (ids[0].provider.as_str(), ids[0].user_id.as_str()),
            ("EMAIL", rows[0].id.as_str())
        );
        let mut docs: Vec<(String, String)> = h
            .repo
            .consents
            .lock()
            .unwrap()
            .iter()
            .map(|c| (c.document.clone(), c.version.clone()))
            .collect();
        docs.sort();
        assert_eq!(
            docs,
            vec![
                ("PRIVACY".to_owned(), "p1".to_owned()),
                ("TERMS".to_owned(), "t1".to_owned())
            ]
        );
        assert_eq!(h.repo.sessions.lock().unwrap().len(), 1);
        h.until("auth.signedUp", || h.events.topics() == vec![SIGNED_UP])
            .await;
        // the next sign-in is the same member
        let again = h.cases.sign_in(&email("a@x.io"), &ctx).await.unwrap();
        assert!(!again.is_new_user);
        assert!(!again.needs_consent);
        assert_eq!(again.user.id, p.user.id);
        assert_eq!(h.members.rows.lock().unwrap().len(), 1);
        // no consent given and none on record: the first sign-in is refused
        let mut none = sign_in_ctx("d2");
        none.consent = None;
        let e = h.cases.sign_in(&email("b@x.io"), &none).await.unwrap_err();
        assert_eq!(e.code(), "CONSENT_REQUIRED");
    }

    #[tokio::test]
    async fn link_by_email() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let ctx = sign_in_ctx("d1");
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        h.repo
            .identities
            .lock()
            .unwrap()
            .push(identity("u1", "EMAIL", "a@x.io", "a@x.io"));
        let google = VerifiedSignIn {
            provider: AuthProvider::Google,
            subject: "g1".into(),
            email: Some("a@x.io".into()),
            email_verified: true,
            name: Some("Ada".into()),
            password_hash: None,
        };
        let p = h.cases.sign_in(&google, &ctx).await.unwrap();
        assert_eq!(p.user.id, "u1");
        assert!(!p.is_new_user);
        assert_eq!(h.repo.identities.lock().unwrap().len(), 2);
        // the missing name is filled from the provider
        assert_eq!(
            h.members.rows.lock().unwrap()[0].name.as_deref(),
            Some("Ada")
        );
    }

    #[tokio::test]
    async fn lost_race() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let ctx = sign_in_ctx("d1");
        // the other sign-in wins: its member and identity exist on the second pass
        h.members.conflicts.store(1, Ordering::SeqCst);
        *h.members.winner.lock().unwrap() = Some(member("u9", "a@x.io", "ONBOARDING"));
        h.repo
            .identities
            .lock()
            .unwrap()
            .push(identity("u9", "EMAIL", "a@x.io", "a@x.io"));
        let p = h.cases.sign_in(&email("a@x.io"), &ctx).await.unwrap();
        assert_eq!(p.user.id, "u9");
        assert!(!p.is_new_user);
        assert_eq!(h.members.creates.load(Ordering::SeqCst), 1);
        // two lost races in a row: IDENTITY_IN_USE
        let h = Harness::with_db().unwrap();
        h.members.conflicts.store(2, Ordering::SeqCst);
        let e = h.cases.sign_in(&email("c@x.io"), &ctx).await.unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "IDENTITY_IN_USE"));
        assert_eq!(h.members.creates.load(Ordering::SeqCst), 2);
    }
}

mod sign_in_with_google {
    use crate::harness::{Harness, sign_in_ctx};
    use oxb_mod_auth::app::IdpSettings;
    use oxb_mod_auth_port::VerifiedIdentity;

    fn on() -> IdpSettings {
        IdpSettings {
            google_client_ids: vec!["g".into()],
        }
    }

    #[tokio::test]
    async fn signs_a_verified_token_in() {
        let Some(h) = Harness::with_db_and(on()) else {
            return;
        };
        *h.verifier.0.lock().unwrap() = Some(VerifiedIdentity {
            subject: "g1".into(),
            email: Some("a@x.io".into()),
            email_verified: true,
            name: Some("Ada".into()),
        });
        let p = h
            .cases
            .sign_in_with_google("t", &sign_in_ctx("d1"))
            .await
            .unwrap();
        assert!(p.is_new_user);
        let m = h.members.rows.lock().unwrap()[0].clone();
        assert_eq!(
            (m.email.as_str(), m.name.as_deref()),
            ("a@x.io", Some("Ada"))
        );
        assert_eq!(h.repo.identities.lock().unwrap()[0].provider, "GOOGLE");
    }
}

mod sign_out {
    use crate::harness::{Harness, session_row, sign_in_ctx};
    use oxb_infra_cache::Cache;
    use oxb_mod_auth::domain::session_cache_key;
    use std::time::Duration;

    async fn cached(h: &Harness, id: &str) {
        h.cache
            .set(&session_cache_key(id), b"x", Duration::from_secs(60))
            .await
            .unwrap();
    }

    async fn is_cached(h: &Harness, id: &str) -> bool {
        h.cache.get(&session_cache_key(id)).await.unwrap().is_some()
    }

    #[tokio::test]
    async fn sign_out_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let _ = sign_in_ctx("d1");
        h.repo
            .sessions
            .lock()
            .unwrap()
            .push(session_row(&h, "s1", "u1", "d1", "t1"));
        cached(&h, "s1").await;
        h.cases.sign_out("s1").await.unwrap();
        assert!(h.repo.sessions.lock().unwrap()[0].revoked_at.is_some());
        h.until("auth.signedOut", || {
            h.events.topics() == vec!["auth.signedOut"]
        })
        .await;
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert!(!is_cached(&h, "s1").await);
        let e = h.events.0.lock().unwrap()[0].1.clone();
        assert_eq!(e["userId"], "u1");
        assert_eq!(e["deviceId"], "d1");
        assert_eq!(e["sessionId"], "s1");
        // an unknown session is a quiet success without an event
        h.cases.sign_out("nope").await.unwrap();
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(h.events.topics().len(), 1);
    }
}

mod sign_out_everywhere {
    use crate::harness::{Harness, session_row};
    use oxb_infra_cache::Cache;
    use oxb_mod_auth::domain::session_cache_key;
    use std::time::Duration;

    async fn cached(h: &Harness, id: &str) {
        h.cache
            .set(&session_cache_key(id), b"x", Duration::from_secs(60))
            .await
            .unwrap();
    }

    async fn is_cached(h: &Harness, id: &str) -> bool {
        h.cache.get(&session_cache_key(id)).await.unwrap().is_some()
    }

    #[tokio::test]
    async fn sign_out_everywhere_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        for (id, user) in [("s1", "u1"), ("s2", "u1"), ("s3", "u2")] {
            h.repo
                .sessions
                .lock()
                .unwrap()
                .push(session_row(&h, id, user, "d", id));
            cached(&h, id).await;
        }
        h.cases.sign_out_everywhere("u1").await.unwrap();
        h.until("auth.signedOutEverywhere", || {
            h.events.topics() == vec!["auth.signedOutEverywhere"]
        })
        .await;
        let live: Vec<String> = h
            .repo
            .sessions
            .lock()
            .unwrap()
            .iter()
            .filter(|s| s.revoked_at.is_none())
            .map(|s| s.id.clone())
            .collect();
        assert_eq!(live, vec!["s3"]);
        assert!(!is_cached(&h, "s1").await);
        assert!(!is_cached(&h, "s2").await);
        assert!(is_cached(&h, "s3").await);
        assert_eq!(h.events.0.lock().unwrap()[0].1["userId"], "u1");
        // revoke_all_sessions ends the rest without an event
        h.cases.revoke_all_sessions("u2").await.unwrap();
        assert!(
            h.repo
                .sessions
                .lock()
                .unwrap()
                .iter()
                .all(|s| s.revoked_at.is_some())
        );
        assert!(!is_cached(&h, "s3").await);
        assert_eq!(h.events.topics().len(), 1);
    }
}

mod verify_email_otp {
    use crate::harness::{Harness, sign_in_ctx};
    use oxb_kernel_core::enums::Locale;

    #[tokio::test]
    async fn verify_email_otp_rules() {
        let Some(h) = Harness::with_db() else {
            return;
        };
        let ctx = sign_in_ctx("d1");
        let ch = h
            .cases
            .request_email_otp("a@x.io", Locale::En, "1.1.1.1")
            .await
            .unwrap();
        let code = h.mailed_code("a@x.io");
        let first = h
            .cases
            .verify_email_otp(&ch.challenge_id, &code, &ctx)
            .await
            .unwrap();
        assert!(first.is_new_user);
        assert_eq!(h.members.rows.lock().unwrap()[0].email, "a@x.io");
        // the code is single use
        let e = h
            .cases
            .verify_email_otp(&ch.challenge_id, &code, &ctx)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "OTP_EXPIRED");
        h.clear_cooldown("a@x.io").await;
        let ch = h
            .cases
            .request_email_otp("a@x.io", Locale::En, "1.1.1.1")
            .await
            .unwrap();
        let code = h.mailed_code("a@x.io");
        let next = h
            .cases
            .verify_email_otp(&ch.challenge_id, &code, &ctx)
            .await
            .unwrap();
        assert!(!next.is_new_user);
        assert_eq!(next.user.id, first.user.id);
    }
}

mod passwords {
    //! ACC-196..ACC-205 and the password step-up of SEC-9 (OXB-15.45).
    use oxb_kernel_core::Clock;
    use oxb_kernel_http::{MemberPrincipal, StepUpChecker};
    use oxb_mod_auth::app::StepUpGate;

    use crate::harness::{Harness, member, session_row, sign_in_ctx};

    /// The harness on `TEST_DATABASE_URL`, or the test returns (skipped).
    macro_rules! DB {
        ($h:expr) => {
            match $h {
                Some(h) => h,
                None => return,
            }
        };
    }

    fn principal(user: &str, session: &str) -> MemberPrincipal {
        MemberPrincipal {
            user_id: user.into(),
            session_id: session.into(),
            status: "ACTIVE".into(),
        }
    }

    #[tokio::test]
    async fn sign_up_with_password_rules() {
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        let ctx = sign_in_ctx("d1");
        assert_eq!(
            c.sign_up_with_password("nope", "password1", &ctx)
                .await
                .unwrap_err()
                .code(),
            "INVALID_EMAIL"
        );
        assert_eq!(
            c.sign_up_with_password("a@x.io", "short", &ctx)
                .await
                .unwrap_err()
                .code(),
            "WEAK_PASSWORD"
        );
        // ACC-25: no account without the current consent
        let mut no_consent = sign_in_ctx("d1");
        no_consent.consent = None;
        assert!(
            c.sign_up_with_password("a@x.io", "password1", &no_consent)
                .await
                .is_err()
        );
        let out = c
            .sign_up_with_password(" A@X.io ", "password1", &ctx)
            .await
            .unwrap();
        assert!(out.is_new_user && !out.needs_consent);
        assert_eq!(out.user.status, "ONBOARDING");
        // the identity is not verified and the hash is Argon2id, never the password
        let ids = h.repo.identities.lock().unwrap().clone();
        assert_eq!(ids.len(), 1);
        assert_eq!(ids[0].provider_user_id, "a@x.io");
        assert!(!ids[0].email_verified);
        let hash = h.repo.passwords.lock().unwrap()[&out.user.id].clone();
        assert!(hash.starts_with("$argon2id$v=19$"), "{hash}");
        assert!(!hash.contains("password1"));
        // the same address again: EMAIL_IN_USE, nothing signed in
        let e = c
            .sign_up_with_password("a@x.io", "password2", &sign_in_ctx("d2"))
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "EMAIL_IN_USE"));
        assert_eq!(h.members.rows.lock().unwrap().len(), 1);
        // an address a member holds without an EMAIL identity (a lost race, a Google account)
        h.members.put(member("u-g", "g@x.io", "ACTIVE"));
        h.members
            .conflicts
            .store(2, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(
            c.sign_up_with_password("g@x.io", "password1", &ctx)
                .await
                .unwrap_err()
                .code(),
            "EMAIL_IN_USE"
        );
    }

    #[tokio::test]
    async fn sign_up_with_password_checks_the_ban_list() {
        let h = DB!(Harness::with_db());
        h.bans
            .banned
            .store(true, std::sync::atomic::Ordering::SeqCst);
        let e = h
            .cases
            .sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap_err();
        assert_eq!(e.code(), "ACCOUNT_BANNED");
        assert!(h.members.rows.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn sign_in_with_password_rules() {
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        let up = c
            .sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap();
        // the right password opens a new session of the same member
        let out = c
            .sign_in_with_password(" A@x.io", "password1", &sign_in_ctx("d2"))
            .await
            .unwrap();
        assert_eq!(out.user.id, up.user.id);
        assert!(!out.is_new_user);
        assert_ne!(out.refresh_token, up.refresh_token);
        // wrong password and unknown email: one answer
        let wrong = c
            .sign_in_with_password("a@x.io", "password2", &sign_in_ctx("d2"))
            .await
            .unwrap_err();
        let unknown = c
            .sign_in_with_password("b@x.io", "password1", &sign_in_ctx("d2"))
            .await
            .unwrap_err();
        assert_eq!((wrong.status(), wrong.code()), (401, "INVALID_CREDENTIALS"));
        assert_eq!(
            (unknown.status(), unknown.code(), unknown.message()),
            (wrong.status(), wrong.code(), wrong.message())
        );
        // a code-flow member without a password: the same answer
        let ch = c
            .request_email_otp("c@x.io", oxb_kernel_core::enums::Locale::En, "1.1.1.1")
            .await
            .unwrap();
        let code = h.mailed_code("c@x.io");
        c.verify_email_otp(&ch.challenge_id, &code, &sign_in_ctx("d3"))
            .await
            .unwrap();
        let e = c
            .sign_in_with_password("c@x.io", "password1", &sign_in_ctx("d3"))
            .await
            .unwrap_err();
        assert_eq!(e.message(), wrong.message());
    }

    #[tokio::test]
    async fn a_code_claims_an_unverified_password_account() {
        // ACC-203: whoever signed up with someone else's address loses the password and the
        // sessions once the owner of the inbox signs in with a code
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        let squat = c
            .sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap();
        let ch = c
            .request_email_otp("a@x.io", oxb_kernel_core::enums::Locale::En, "1.1.1.1")
            .await
            .unwrap();
        let code = h.mailed_code("a@x.io");
        let owner = c
            .verify_email_otp(&ch.challenge_id, &code, &sign_in_ctx("d2"))
            .await
            .unwrap();
        assert_eq!(owner.user.id, squat.user.id);
        assert!(h.repo.passwords.lock().unwrap().is_empty());
        assert!(h.repo.identities.lock().unwrap()[0].email_verified);
        let sessions = h.repo.sessions.lock().unwrap().clone();
        let live: Vec<_> = sessions.iter().filter(|s| s.revoked_at.is_none()).collect();
        assert_eq!(live.len(), 1, "only the code's session is live");
        assert_eq!(live[0].device_id, "d2");
        assert_eq!(
            c.sign_in_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
                .await
                .unwrap_err()
                .code(),
            "INVALID_CREDENTIALS"
        );
    }

    #[tokio::test]
    async fn sign_in_with_password_rate_limit() {
        // ACC-199: 20 checks per address and hour, then RATE_LIMITED even with the right password
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        c.sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap();
        for _ in 0..20 {
            let _ = c
                .sign_in_with_password("a@x.io", "wrong-pass", &sign_in_ctx("d1"))
                .await;
        }
        let e = c
            .sign_in_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (429, "RATE_LIMITED"));
        // another address is not limited
        assert_eq!(
            c.sign_in_with_password("b@x.io", "password1", &sign_in_ctx("d1"))
                .await
                .unwrap_err()
                .code(),
            "INVALID_CREDENTIALS"
        );
    }

    #[tokio::test]
    async fn sign_in_with_password_refuses_banned_and_off() {
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        c.sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap();
        h.bans
            .banned
            .store(true, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(
            c.sign_in_with_password("a@x.io", "password1", &sign_in_ctx("d2"))
                .await
                .unwrap_err()
                .code(),
            "ACCOUNT_BANNED"
        );
        let off = DB!(Harness::with_db_methods(false, true));
        assert_eq!(
            off.cases
                .sign_in_with_password("a@x.io", "password1", &sign_in_ctx("d2"))
                .await
                .unwrap_err()
                .code(),
            "AUTH_METHOD_DISABLED"
        );
    }

    #[tokio::test]
    async fn set_password_with_codes_off() {
        let h = DB!(Harness::with_db_methods(true, false));
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        let me = principal("u1", "s1");
        assert!(!c.my_password("u1").await.unwrap());
        assert_eq!(
            c.set_password(&me, "short").await.unwrap_err().code(),
            "WEAK_PASSWORD"
        );
        c.set_password(&me, "password1").await.unwrap();
        assert!(c.my_password("u1").await.unwrap());
        // a second set is refused: change it with the current one
        let e = c.set_password(&me, "password2").await.unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "PASSWORD_ALREADY_SET"));
    }

    #[tokio::test]
    async fn set_password_with_codes_on_needs_a_step_up() {
        let h = DB!(Harness::with_db());
        let c = &h.cases;
        let up = c
            .sign_up_with_password("a@x.io", "password1", &sign_in_ctx("d1"))
            .await
            .unwrap();
        let me = principal(&up.user.id, "s1");
        // the shared guards of the harness have no step-up checker: refused, never open
        assert!(c.set_password(&me, "password2").await.is_err());
    }

    #[tokio::test]
    async fn change_password_rules() {
        let h = DB!(Harness::with_db_methods(true, false));
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        assert_eq!(
            c.change_password("u1", "s1", "password1", "password2")
                .await
                .unwrap_err()
                .code(),
            "PASSWORD_NOT_SET"
        );
        let me = oxb_kernel_http::MemberPrincipal {
            user_id: "u1".into(),
            session_id: "s1".into(),
            status: "ACTIVE".into(),
        };
        c.set_password(&me, "password1").await.unwrap();
        h.repo.sessions.lock().unwrap().extend([
            session_row(&h, "s1", "u1", "d1", "t1"),
            session_row(&h, "s2", "u1", "d2", "t2"),
        ]);
        let e = c
            .change_password("u1", "s1", "wrong-pass", "password2")
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (403, "INVALID_CREDENTIALS"));
        assert_eq!(
            c.change_password("u1", "s1", "password1", "short")
                .await
                .unwrap_err()
                .code(),
            "WEAK_PASSWORD"
        );
        c.change_password("u1", "s1", "password1", "password2")
            .await
            .unwrap();
        // the new password is the one now, the other session ended, this one stays
        c.change_password("u1", "s1", "password2", "password3")
            .await
            .unwrap();
        let sessions = h.repo.sessions.lock().unwrap().clone();
        let s1 = sessions.iter().find(|s| s.id == "s1").unwrap();
        let s2 = sessions.iter().find(|s| s.id == "s2").unwrap();
        assert!(s1.revoked_at.is_none());
        assert!(s2.revoked_at.is_some());
    }

    #[tokio::test]
    async fn step_up_by_password() {
        let h = DB!(Harness::with_db_methods(true, false));
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        let g = StepUpGate::new(h.cache.clone(), h.clock.clone());
        let me = principal("u1", "s1");
        assert_eq!(
            c.verify_step_up_password("u1", "s1", "password1")
                .await
                .unwrap_err()
                .code(),
            "PASSWORD_NOT_SET"
        );
        c.set_password(&me, "password1").await.unwrap();
        let e = c
            .verify_step_up_password("u1", "s1", "wrong-pass")
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (403, "INVALID_CREDENTIALS"));
        assert!(g.require_step_up(&me).await.is_err());
        let until = c
            .verify_step_up_password("u1", "s1", "password1")
            .await
            .unwrap();
        assert_eq!(until - h.clock.now(), chrono::TimeDelta::minutes(5));
        // the mark is the calling session's only (SEC-9)
        g.require_step_up(&me).await.unwrap();
        assert!(g.require_step_up(&principal("u1", "s2")).await.is_err());
        // and the code flows are off
        assert_eq!(
            c.request_step_up_otp("u1", oxb_kernel_core::enums::Locale::En)
                .await
                .unwrap_err()
                .code(),
            "AUTH_METHOD_DISABLED"
        );
    }

    #[tokio::test]
    async fn step_up_by_password_rate_limit() {
        let h = DB!(Harness::with_db_methods(true, false));
        h.members.put(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        c.set_password(&principal("u1", "s1"), "password1")
            .await
            .unwrap();
        for _ in 0..10 {
            let _ = c.verify_step_up_password("u1", "s1", "wrong-pass").await;
        }
        assert_eq!(
            c.verify_step_up_password("u1", "s1", "password1")
                .await
                .unwrap_err()
                .code(),
            "RATE_LIMITED"
        );
    }
}
