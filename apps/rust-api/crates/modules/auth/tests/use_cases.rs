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
