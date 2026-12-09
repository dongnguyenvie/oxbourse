//! The use cases of the module on Postgres (`TEST_DATABASE_URL`, skipped when it is not set),
//! with the fakes of `harness` (ENG-440, ENG-442).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod harness;

mod admin_directory {
    use crate::harness::*;

    async fn db_email(db: &oxb_kernel_db::Db, id: &str) -> String {
        oxb_kernel_testkit::fetch_string(
            db,
            "SELECT email FROM users WHERE id = $1::uuid",
            &[id.into()],
        )
        .await
    }

    #[tokio::test]
    async fn admin_search_rules() {
        use oxb_kernel_core::enums::MemberStatus;
        use oxb_kernel_core::paging::PageInput;
        use oxb_mod_users::app::{AdminDirectoryProvider, AdminSearch};
        let Some((h, db)) = Harness::pg() else { return };
        let p = AdminDirectoryProvider::new(h.cases.clone());
        let tag = oxb_kernel_core::ids::new_string()[24..].to_owned();
        let name = |s: &str| format!("Qz{tag}{s}");
        let mk = |status: &'static str, n: String| {
            let db = db.clone();
            async move {
                let id = oxb_kernel_testkit::seed_user_with(
                    &db,
                    &oxb_kernel_testkit::email("adm"),
                    status,
                )
                .await;
                oxb_kernel_testkit::exec(
                    &db,
                    "UPDATE users SET first_name = $2 WHERE id = $1::uuid",
                    &[(&id).into(), (&n).into()],
                )
                .await;
                id
            }
        };
        let (a, b, c) = (
            mk("ACTIVE", name("a")).await,
            mk("ACTIVE", name("b")).await,
            mk("SUSPENDED", name("c")).await,
        );
        let gone = mk("ACTIVE", name("d")).await;
        h.cases.delete_account(&gone, None).await.unwrap();
        let search = |q: &str| AdminSearch {
            query: q.to_owned(),
            can_see_private: true,
            page: PageInput {
                first: 20,
                after: None,
            },
            ..Default::default()
        };
        let ids_of = |page: &oxb_kernel_core::paging::Page<oxb_mod_users::app::AdminListItem>| {
            page.data.iter().map(|i| i.id.clone()).collect::<Vec<_>>()
        };

        // First name prefix (case-insensitive), newest id first.
        let by_name = p.search(search(&format!("qz{tag}"))).await.unwrap();
        let mut want = vec![a.clone(), b.clone(), c.clone(), gone.clone()];
        want.sort();
        want.reverse();
        assert_eq!(ids_of(&by_name), want);
        // Member id.
        assert_eq!(
            ids_of(&p.search(search(&a)).await.unwrap()),
            vec![a.clone()]
        );
        // Email: whole for read_private, refused without.
        let mail = db_email(&db, &a).await;
        assert_eq!(
            ids_of(&p.search(search(&mail.to_uppercase())).await.unwrap()),
            vec![a.clone()]
        );
        let mut no_private = search(&mail);
        no_private.can_see_private = false;
        assert!(p.search(no_private).await.is_err());
        // Status.
        let mut s = search(&format!("qz{tag}"));
        s.status = Some(MemberStatus::Suspended);
        assert_eq!(ids_of(&p.search(s).await.unwrap()), vec![c.clone()]);
        // Keyset on the id: two per page, then the rest.
        let mut s = search(&format!("qz{tag}"));
        s.page = PageInput {
            first: 2,
            after: None,
        };
        let first = p.search(s.clone()).await.unwrap();
        assert_eq!(ids_of(&first), want[..2].to_vec());
        assert!(first.page_info.has_next_page);
        s.page.after = first.page_info.end_cursor.clone();
        let second = p.search(s).await.unwrap();
        assert_eq!(ids_of(&second), want[2..].to_vec());
        assert!(!second.page_info.has_next_page);
        // A deleted account shows no content.
        let row = by_name.data.iter().find(|i| i.id == gone).unwrap();
        assert!(row.deleted && row.email.is_none() && row.first_name.is_none());
        let live = by_name.data.iter().find(|i| i.id == a).unwrap();
        assert_eq!(live.first_name.as_deref(), Some(name("a").as_str()));
    }
}

mod build_data_export {
    use crate::harness::*;

    #[tokio::test]
    async fn build_data_export_job() {
        use oxb_infra_storage::ObjectStore;
        use oxb_mod_users::app::{DataExportRepository, Repository};
        use oxb_mod_users::domain::jobs::BuildDataExportPayload;
        use oxb_mod_users::infra::PgDataExports;
        use std::io::Read;
        let Some((h, db)) = Harness::pg() else { return };
        let member = seed_member(&db, "ACTIVE").await;
        // The consents come through the auth port (ENG-567), not auth's table.
        h.accounts
            .consents
            .lock()
            .unwrap()
            .push(oxb_mod_auth_port::UserConsent {
                document: "TERMS".into(),
                version: "v1".into(),
                accepted_at: h.clock.now(),
                platform: None,
                app_version: None,
            });
        let eid = oxb_kernel_core::ids::new_string();
        PgDataExports
            .create_export(db.conn(), &eid, &member, h.clock.now())
            .await
            .unwrap();
        let job = || BuildDataExportPayload {
            export_id: eid.clone(),
        };

        h.cases.run_build_data_export(job(), 1).await.unwrap();
        let row = PgDataExports
            .find_export(db.conn(), &eid)
            .await
            .unwrap()
            .unwrap();
        let key = format!("exports/{member}/{eid}.zip");
        assert_eq!(row.status, "READY");
        assert_eq!(row.storage_key.as_deref(), Some(key.as_str()));
        assert_eq!(row.ready_at, Some(h.clock.now()));
        assert_eq!(
            row.expires_at,
            Some(h.clock.now() + chrono::TimeDelta::days(7))
        );
        let body = h.storage.get(&key).await.unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(body)).unwrap();
        let mut names: Vec<String> = zip
            .file_names()
            .filter_map(Result::ok)
            .map(|n| n.into_owned())
            .collect();
        names.sort();
        assert_eq!(names, ["README.txt", "account.json", "consents.json",]);
        let mut consents = String::new();
        zip.by_name("consents.json")
            .unwrap()
            .read_to_string(&mut consents)
            .unwrap();
        assert!(consents.contains("\"document\": \"TERMS\""), "{consents}");
        let email = oxb_mod_users::infra::PgStore
            .find_user(db.conn(), &member)
            .await
            .unwrap()
            .unwrap()
            .email;
        assert_eq!(h.mail.to(&email).len(), 1, "data-export-ready mailed");

        // Not PENDING any more (a redelivery) and no such row: no-ops, no second mail.
        h.cases.run_build_data_export(job(), 2).await.unwrap();
        h.cases
            .run_build_data_export(
                BuildDataExportPayload {
                    export_id: oxb_kernel_core::ids::new_string(),
                },
                1,
            )
            .await
            .unwrap();
        assert_eq!(h.mail.sent().len(), 1);
    }
}

mod complete_onboarding {
    use crate::harness::*;

    #[tokio::test]
    async fn complete_onboarding_publishes() {
        use oxb_mod_users_port::ONBOARDED;
        let Some((h, db)) = Harness::pg() else { return };
        let id = oxb_kernel_testkit::seed_user_with(
            &db,
            &oxb_kernel_testkit::email("onb"),
            "ONBOARDING",
        )
        .await;
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET first_name = 'Lan' WHERE id = $1::uuid",
            &[(&id).into()],
        )
        .await;
        let me = h.cases.complete_onboarding(&id).await.unwrap();
        assert!(me.onboarding.completed);
        let row = oxb_mod_users::infra::PgStore;
        let u = oxb_mod_users::app::Repository::find_user(&row, db.conn(), &id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(u.status, "ACTIVE");
        assert!(u.onboarding_completed_at.is_some());
        assert_eq!(outbox_count(&db, ONBOARDED, &id).await, 1);

        // Once: a second call answers as is and publishes nothing.
        h.cases.complete_onboarding(&id).await.unwrap();
        assert_eq!(outbox_count(&db, ONBOARDED, &id).await, 1);
    }
}

mod confirm_email_change {
    use crate::harness::*;

    use oxb_kernel_core::codes;
    use oxb_mod_users::app::contact_change::PendingChange;
    use oxb_mod_users::app::contact_change::email_change_key;

    use oxb_mod_users::app::Repository;

    async fn pend(h: &Harness, id: &str, email: &str) {
        h.cases
            .set_pending_change(
                &email_change_key(id),
                &PendingChange {
                    challenge_id: "chal".into(),
                    value: email.to_owned(),
                },
            )
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn confirm_email_change_rules() {
        use oxb_infra_cache::Cache;
        let Some((h, db)) = Harness::pg() else { return };
        let old = oxb_kernel_testkit::email("old");
        let id = oxb_kernel_testkit::seed_user(&db, &old).await;

        // No pending change: the code is no longer valid.
        let e = h
            .cases
            .confirm_email_change(&id, "123456")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::OTP_EXPIRED);

        let new = oxb_kernel_testkit::email("new");
        pend(&h, &id, &new).await;
        *h.accounts.otp_email.lock().unwrap() = Some(new.clone());
        *h.accounts.previous_email.lock().unwrap() = old.clone();
        let got = h.cases.confirm_email_change(&id, "123456").await.unwrap();
        assert_eq!(got, new);
        let u = oxb_mod_users::infra::PgStore
            .find_user(db.conn(), &id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(u.email, new);
        assert_eq!(
            h.accounts.email_identity_calls.lock().unwrap().as_slice(),
            [(id.clone(), new.clone())]
        );
        assert_eq!(
            h.accounts.identity_locks.lock().unwrap().as_slice(),
            std::slice::from_ref(&id)
        );
        assert!(h.cache.get(&email_change_key(&id)).await.unwrap().is_none());
        assert_eq!(h.mail.to(&old).len(), 1, "notice to the old address");
        assert!(h.mail.to(&new).is_empty());

        // The users row refuses an address another member holds: IDENTITY_IN_USE, row unchanged.
        let other = oxb_kernel_testkit::email("other");
        oxb_kernel_testkit::seed_user(&db, &other).await;
        pend(&h, &id, &other).await;
        *h.accounts.otp_email.lock().unwrap() = Some(other.clone());
        let e = h.cases.confirm_email_change(&id, "1").await.unwrap_err();
        assert_eq!(e.code(), codes::IDENTITY_IN_USE);
        let u = oxb_mod_users::infra::PgStore
            .find_user(db.conn(), &id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(u.email, new);
    }
}

mod delete_account {
    use crate::harness::*;

    #[tokio::test]
    async fn delete_account_rules() {
        use oxb_kernel_core::codes;
        use oxb_mod_users::app::Repository;
        use oxb_mod_users::domain::jobs::{PURGE_ACCOUNT, purge_job_id};
        use oxb_mod_users_port::DELETED;
        let Some((h, db)) = Harness::pg() else { return };
        let id = seed_member(&db, "SUSPENDED").await;
        let out = h
            .cases
            .delete_account(&id, Some("  moving  "))
            .await
            .unwrap();
        assert_eq!(out.deleted_at, h.clock.now());
        assert_eq!(out.purge_at, h.clock.now() + chrono::TimeDelta::days(30));

        let u = oxb_mod_users::infra::PgStore
            .find_user(db.conn(), &id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(u.status, "DELETED");
        assert_eq!(u.status_before_deletion.as_deref(), Some("SUSPENDED"));
        assert_eq!(u.deletion_reason.as_deref(), Some("moving"));
        assert_eq!(u.purge_after, Some(out.purge_at));
        assert_eq!(outbox_count(&db, DELETED, &id).await, 1);
        assert_eq!(
            h.accounts.revoked_sessions.lock().unwrap().as_slice(),
            std::slice::from_ref(&id)
        );
        {
            let jobs = h.queue.jobs.lock().unwrap();
            let purge = jobs.iter().find(|j| j.name == PURGE_ACCOUNT).unwrap();
            assert_eq!(
                purge.opts.dedupe_id.as_deref(),
                Some(purge_job_id(&id, out.purge_at).as_str())
            );
            assert_eq!(
                purge.opts.delay,
                Some(std::time::Duration::from_secs(30 * 24 * 3600))
            );
        }

        // Already deleted, and no such member: NOT_FOUND, and no second event.
        let e = h.cases.delete_account(&id, None).await.unwrap_err();
        assert_eq!(e.code(), codes::NOT_FOUND);
        assert_eq!(outbox_count(&db, DELETED, &id).await, 1);
        let e = h
            .cases
            .delete_account(&oxb_kernel_core::ids::new_string(), None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::NOT_FOUND);
    }
}

mod member_metrics {
    use crate::harness::*;
    use chrono::TimeZone;

    #[tokio::test]
    async fn active_counts() {
        use oxb_mod_users::app::MemberMetricsProvider;
        let Some((_, db)) = Harness::pg() else { return };
        let p = MemberMetricsProvider::new(db.clone());
        // A day start far from the real data: the counts are exact for the members seeded here.
        let start = chrono::Utc.with_ymd_and_hms(2031, 6, 15, 0, 0, 0).unwrap();
        // Rows an earlier run left in the window go out of it.
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET last_active_at = NULL WHERE last_active_at >= $1",
            &[(start - chrono::Duration::days(60)).into()],
        )
        .await;
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET created_at = now() WHERE created_at >= $1 AND created_at < $2",
            &[start.into(), (start + chrono::Duration::days(3)).into()],
        )
        .await;
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET onboarding_completed_at = NULL WHERE onboarding_completed_at >= $1 AND onboarding_completed_at < $2",
            &[start.into(), (start + chrono::Duration::days(3)).into()],
        )
        .await;
        let before = p.active_counts(start).await.unwrap();
        assert_eq!(before, (0, 0, 0), "nothing is active that far out");
        for hours_ago in [-1, 24 * 3, 24 * 20, 24 * 40] {
            let id = seed_member(&db, "ACTIVE").await;
            oxb_kernel_testkit::exec(
                &db,
                "UPDATE users SET last_active_at = $2 WHERE id = $1::uuid",
                &[
                    (&id).into(),
                    (start - chrono::Duration::hours(hours_ago)).into(),
                ],
            )
            .await;
        }
        // The windows start at the day start, 6 and 29 days before it (the 40 day one is outside all).
        let (dau, wau, mau) = p.active_counts(start).await.unwrap();
        assert_eq!((dau, wau, mau), (1, 2, 3));
        // The sign-up and onboarding counts follow created_at / onboarding_completed_at.
        let id = seed_member(&db, "ACTIVE").await;
        let t0 = start + chrono::Duration::days(1);
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET created_at = $2, onboarding_completed_at = $2 WHERE id = $1::uuid",
            &[(&id).into(), t0.into()],
        )
        .await;
        let end = t0 + chrono::Duration::hours(1);
        assert_eq!(p.sign_up_ids(t0, end).await.unwrap(), vec![id]);
        assert_eq!(p.onboarding_completions(t0, end).await.unwrap(), 1);
        assert_eq!(
            p.onboarding_completions(end, end + chrono::Duration::days(1))
                .await
                .unwrap(),
            0
        );
    }
}

mod my_data_export {
    use crate::harness::*;

    #[tokio::test]
    async fn my_data_export_latest() {
        use oxb_mod_users::app::DataExportRepository;
        use oxb_mod_users::infra::PgDataExports;
        let Some((h, db)) = Harness::pg() else { return };
        let id = seed_member(&db, "ACTIVE").await;
        assert!(h.cases.my_data_export(&id).await.unwrap().is_none());
        let now = chrono::Utc::now();
        let (old, new) = (
            oxb_kernel_core::ids::new_string(),
            oxb_kernel_core::ids::new_string(),
        );
        PgDataExports
            .create_export(db.conn(), &old, &id, now - chrono::Duration::hours(2))
            .await
            .unwrap();
        PgDataExports
            .create_export(db.conn(), &new, &id, now - chrono::Duration::hours(1))
            .await
            .unwrap();
        assert_eq!(h.cases.my_data_export(&id).await.unwrap().unwrap().id, new);
        // Any status counts: a FAILED newest row is still the one returned.
        PgDataExports
            .mark_export_failed(db.conn(), &new)
            .await
            .unwrap();
        let got = h.cases.my_data_export(&id).await.unwrap().unwrap();
        assert_eq!(
            (got.id.as_str(), got.status.as_str()),
            (new.as_str(), "FAILED")
        );
    }
}

mod notifications_reads {
    use crate::harness::*;

    #[tokio::test]
    async fn mail_members_repo() {
        use oxb_mod_users::app::NotificationsReadsProvider;
        let Some((h, db)) = Harness::pg() else { return };
        let p = NotificationsReadsProvider::new(h.cases.clone());
        let mail = format!("Mixed.{}@Example.test", oxb_kernel_core::ids::new_string());
        let id = oxb_kernel_testkit::seed_user(&db, &mail.to_lowercase()).await;
        let other = seed_member(&db, "ACTIVE").await;
        let got = p.mail_members(&[id.clone(), other.clone()]).await.unwrap();
        assert_eq!(got.len(), 2);
        assert_eq!(got[&id].id, id);
        assert_eq!(got[&id].email, mail.to_lowercase());
        assert_eq!(got[&other].first_name.as_deref(), Some("Lan"));
        assert_eq!(
            p.mail_member_id_by_email(&mail).await.unwrap(),
            Some(id.clone())
        );
        assert_eq!(
            p.mail_member_id_by_email(&mail.to_uppercase())
                .await
                .unwrap(),
            Some(id)
        );
        assert_eq!(
            p.mail_member_id_by_email("nobody@example.test")
                .await
                .unwrap(),
            None
        );
    }
}

mod publish_deleted {

    #[tokio::test]
    async fn publish_deleted_outbox() {
        use crate::harness::outbox_count;
        use oxb_kernel_core::ids;
        use oxb_mod_users_port::{DELETED, Deleted};
        let Some((h, db)) = crate::harness::Harness::pg() else {
            return;
        };
        let (kept, dropped) = (ids::new_string(), ids::new_string());
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_deleted(
                &mut tx,
                &Deleted {
                    user_id: kept.clone(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(outbox_count(&db, DELETED, &kept).await, 1);

        // The row rides the caller's transaction: a rollback takes it away.
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_deleted(
                &mut tx,
                &Deleted {
                    user_id: dropped.clone(),
                },
            )
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(outbox_count(&db, DELETED, &dropped).await, 0);
    }
}

mod publish_onboarded {

    #[tokio::test]
    async fn publish_onboarded_outbox() {
        use crate::harness::outbox_count;
        use oxb_kernel_core::ids;
        use oxb_mod_users_port::{ONBOARDED, Onboarded};
        let Some((h, db)) = crate::harness::Harness::pg() else {
            return;
        };
        let (kept, dropped) = (ids::new_string(), ids::new_string());
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_onboarded(
                &mut tx,
                &Onboarded {
                    user_id: kept.clone(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(outbox_count(&db, ONBOARDED, &kept).await, 1);

        // The row rides the caller's transaction: a rollback takes it away.
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_onboarded(
                &mut tx,
                &Onboarded {
                    user_id: dropped.clone(),
                },
            )
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(outbox_count(&db, ONBOARDED, &dropped).await, 0);
    }
}

mod publish_purged {

    #[tokio::test]
    async fn publish_purged_outbox() {
        use crate::harness::outbox_count;
        use oxb_kernel_core::ids;
        use oxb_mod_users_port::{PURGED, Purged};
        let Some((h, db)) = crate::harness::Harness::pg() else {
            return;
        };
        let (kept, dropped) = (ids::new_string(), ids::new_string());
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_purged(
                &mut tx,
                &Purged {
                    user_id: kept.clone(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(outbox_count(&db, PURGED, &kept).await, 1);

        // The row rides the caller's transaction: a rollback takes it away.
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_purged(
                &mut tx,
                &Purged {
                    user_id: dropped.clone(),
                },
            )
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(outbox_count(&db, PURGED, &dropped).await, 0);
    }
}

mod publish_restored {

    #[tokio::test]
    async fn publish_restored_outbox() {
        use crate::harness::outbox_count;
        use oxb_kernel_core::ids;
        use oxb_mod_users_port::{RESTORED, Restored};
        let Some((h, db)) = crate::harness::Harness::pg() else {
            return;
        };
        let (kept, dropped) = (ids::new_string(), ids::new_string());
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_restored(
                &mut tx,
                &Restored {
                    user_id: kept.clone(),
                },
            )
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(outbox_count(&db, RESTORED, &kept).await, 1);

        // The row rides the caller's transaction: a rollback takes it away.
        let mut tx = db.begin().await.unwrap();
        h.cases
            .publish_restored(
                &mut tx,
                &Restored {
                    user_id: dropped.clone(),
                },
            )
            .await
            .unwrap();
        tx.rollback().await.unwrap();
        assert_eq!(outbox_count(&db, RESTORED, &dropped).await, 0);
    }
}

mod purge_account {
    use crate::harness::*;

    #[tokio::test]
    async fn purge_account_job() {
        use oxb_infra_storage::ObjectStore;
        use oxb_mod_users::app::{DataExportRepository, Repository};
        use oxb_mod_users::domain::jobs::{PURGE_ACCOUNT, PurgeAccountPayload};
        use oxb_mod_users::infra::{PgDataExports, PgStore};
        use oxb_mod_users_port::PURGED;
        let Some((h, db)) = Harness::pg() else { return };
        let job = |id: &str| PurgeAccountPayload {
            user_id: id.to_owned(),
        };

        let id = seed_member(&db, "ACTIVE").await;
        let eid = oxb_kernel_core::ids::new_string();
        let key = format!("exports/{id}/{eid}.zip");
        PgDataExports
            .create_export(db.conn(), &eid, &id, h.clock.now())
            .await
            .unwrap();
        PgDataExports
            .mark_export_ready(
                db.conn(),
                &eid,
                h.clock.now(),
                h.clock.now(),
                &key,
                "test-bucket",
                3,
            )
            .await
            .unwrap();
        h.storage
            .put(&key, b"zip".to_vec(), "application/zip")
            .await
            .unwrap();

        // Never deleted: nothing happens.
        h.cases.run_purge_account(job(&id)).await.unwrap();
        assert_eq!(outbox_count(&db, PURGED, &id).await, 0);

        let out = h.cases.delete_account(&id, Some("bye")).await.unwrap();
        h.queue.jobs.lock().unwrap().clear();

        // Early: the job schedules itself for the purge date and leaves the row.
        h.cases.run_purge_account(job(&id)).await.unwrap();
        {
            let jobs = h.queue.jobs.lock().unwrap();
            assert_eq!(jobs.len(), 1);
            assert_eq!(jobs[0].name, PURGE_ACCOUNT);
            assert_eq!(
                jobs[0].opts.dedupe_id.as_deref(),
                Some(oxb_mod_users::domain::jobs::purge_job_id(&id, out.purge_at).as_str())
            );
        }
        assert!(h.storage.contains(&key));
        assert_eq!(outbox_count(&db, PURGED, &id).await, 0);

        // Due: tombstone, export rows and files gone, one `users.purged` row, the auth data purged.
        h.clock
            .advance(std::time::Duration::from_secs(31 * 24 * 3600));
        h.cases.run_purge_account(job(&id)).await.unwrap();
        let u = PgStore.find_user(db.conn(), &id).await.unwrap().unwrap();
        assert!(u.purged_at.is_some());
        assert_eq!(u.email, oxb_mod_users::domain::purged_email(&id));
        assert_eq!(
            (u.first_name, u.phone, u.deletion_reason),
            (None, None, None)
        );
        assert_eq!(
            oxb_kernel_testkit::count_of(&db, "data_exports", "user_id", &id).await,
            0
        );
        assert!(!h.storage.contains(&key));
        assert_eq!(outbox_count(&db, PURGED, &id).await, 1);
        assert_eq!(
            h.accounts.purged_members.lock().unwrap().as_slice(),
            std::slice::from_ref(&id)
        );

        // Purged already: a retry is a no-op.
        h.cases.run_purge_account(job(&id)).await.unwrap();
        assert_eq!(outbox_count(&db, PURGED, &id).await, 1);

        // Restored before the job ran: a no-op.
        let back = seed_member(&db, "ACTIVE").await;
        h.cases.delete_account(&back, None).await.unwrap();
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET status = 'ACTIVE', deleted_at = NULL, purge_after = NULL WHERE id = $1::uuid",
            &[(&back).into()],
        )
        .await;
        h.cases.run_purge_account(job(&back)).await.unwrap();
        assert!(
            PgStore
                .find_user(db.conn(), &back)
                .await
                .unwrap()
                .unwrap()
                .purged_at
                .is_none()
        );

        // A retry after the files went but the rows stayed (NotFound is fine) finishes the purge.
        let half = seed_member(&db, "ACTIVE").await;
        let (heid, hkey) = (
            oxb_kernel_core::ids::new_string(),
            "exports/gone.zip".to_owned(),
        );
        PgDataExports
            .create_export(db.conn(), &heid, &half, h.clock.now())
            .await
            .unwrap();
        PgDataExports
            .mark_export_ready(
                db.conn(),
                &heid,
                h.clock.now(),
                h.clock.now(),
                &hkey,
                "test-bucket",
                3,
            )
            .await
            .unwrap();
        h.cases.delete_account(&half, None).await.unwrap();
        h.clock
            .advance(std::time::Duration::from_secs(31 * 24 * 3600));
        h.cases.run_purge_account(job(&half)).await.unwrap();
        assert!(
            PgStore
                .find_user(db.conn(), &half)
                .await
                .unwrap()
                .unwrap()
                .purged_at
                .is_some()
        );
        assert_eq!(outbox_count(&db, PURGED, &half).await, 1);
    }
}

mod restore_account {
    use crate::harness::*;

    use oxb_kernel_core::codes;

    use oxb_mod_auth_port::{ClientMeta, DeviceInput};

    use oxb_mod_users_port::RESTORED;

    fn device() -> DeviceInput {
        DeviceInput {
            device_id: "d1".into(),
            platform: "IOS".into(),
            device_name: None,
            app_version: None,
        }
    }

    /// A member in `status` that deleted the account and holds a restore token `tok`.
    async fn deleted(h: &Harness, db: &oxb_kernel_db::Db, status: &str, tok: &str) -> String {
        let id = seed_member(db, status).await;
        h.cases.delete_account(&id, None).await.unwrap();
        h.accounts
            .restore_tokens
            .lock()
            .unwrap()
            .insert(tok.to_owned(), id.clone());
        id
    }

    async fn status_of(db: &oxb_kernel_db::Db, id: &str) -> (String, bool) {
        oxb_kernel_testkit::fetch_string_bool(
            db,
            "SELECT status, deleted_at IS NULL FROM users WHERE id = $1::uuid",
            &[id.into()],
        )
        .await
    }

    #[tokio::test]
    async fn restore_account_rules() {
        let Some((h, db)) = Harness::pg() else { return };
        let meta = ClientMeta::default();

        // ACTIVE comes back ACTIVE and gets a session; one `users.restored` row.
        let id = deleted(&h, &db, "ACTIVE", "t-active").await;
        let p = h
            .cases
            .restore_account("t-active", &device(), &meta)
            .await
            .unwrap();
        assert_eq!(p.user.id, id);
        assert_eq!(status_of(&db, &id).await, ("ACTIVE".into(), true));
        assert_eq!(outbox_count(&db, RESTORED, &id).await, 1);
        assert_eq!(
            h.accounts.started_sessions.lock().unwrap().as_slice(),
            std::slice::from_ref(&id)
        );

        // The token is single use.
        let e = h
            .cases
            .restore_account("t-active", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::RESTORE_UNAVAILABLE);
        assert_eq!(outbox_count(&db, RESTORED, &id).await, 1);

        // Never finished onboarding: ONBOARDING.
        let fresh = oxb_kernel_testkit::seed_user(&db, &oxb_kernel_testkit::email("rs")).await;
        h.cases.delete_account(&fresh, None).await.unwrap();
        h.accounts
            .restore_tokens
            .lock()
            .unwrap()
            .insert("t-onb".into(), fresh.clone());
        h.cases
            .restore_account("t-onb", &device(), &meta)
            .await
            .unwrap();
        assert_eq!(status_of(&db, &fresh).await.0, "ONBOARDING");

        // A suspension survives: restored as SUSPENDED, answered ACCOUNT_SUSPENDED with `until`.
        let sus = deleted(&h, &db, "SUSPENDED", "t-sus").await;
        let until = h.clock.now() + chrono::TimeDelta::days(7);
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET suspended_until = $2 WHERE id = $1::uuid",
            &[(&sus).into(), until.into()],
        )
        .await;
        let e = h
            .cases
            .restore_account("t-sus", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::ACCOUNT_SUSPENDED);
        assert_eq!(
            e.extra().get("until"),
            Some(&serde_json::json!(
                until.to_rfc3339_opts(chrono::SecondsFormat::AutoSi, true)
            ))
        );
        assert_eq!(status_of(&db, &sus).await, ("SUSPENDED".into(), true));
        assert_eq!(outbox_count(&db, RESTORED, &sus).await, 1);

        // A ban survives: refused, the account stays DELETED.
        let banned = deleted(&h, &db, "BANNED", "t-ban").await;
        let e = h
            .cases
            .restore_account("t-ban", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::ACCOUNT_BANNED);
        assert_eq!(status_of(&db, &banned).await, ("DELETED".into(), false));
        assert_eq!(outbox_count(&db, RESTORED, &banned).await, 0);

        // Purged: nothing to restore.
        let purged = deleted(&h, &db, "ACTIVE", "t-purged").await;
        oxb_kernel_testkit::exec(
            &db,
            "UPDATE users SET purged_at = now() WHERE id = $1::uuid",
            &[(&purged).into()],
        )
        .await;
        let e = h
            .cases
            .restore_account("t-purged", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::RESTORE_UNAVAILABLE);

        // Past the 30 days: unavailable. An unknown token too.
        let late = deleted(&h, &db, "ACTIVE", "t-late").await;
        h.clock
            .advance(std::time::Duration::from_secs(31 * 24 * 3600));
        let e = h
            .cases
            .restore_account("t-late", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::RESTORE_UNAVAILABLE);
        assert_eq!(status_of(&db, &late).await.0, "DELETED");
        let e = h
            .cases
            .restore_account("nope", &device(), &meta)
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::RESTORE_UNAVAILABLE);
    }
}

mod support_reads {
    use crate::harness::*;

    #[tokio::test]
    async fn support_members_repo() {
        use oxb_mod_users::app::SupportReadsProvider;
        let Some((h, db)) = Harness::pg() else { return };
        let p = SupportReadsProvider::new(h.cases.clone());
        let named = seed_member(&db, "ACTIVE").await;
        // `users.email` is NOT NULL: an account without an address stores the empty string.
        oxb_kernel_testkit::exec(&db, "DELETE FROM users WHERE email = ''", &[]).await;
        let bare = oxb_kernel_testkit::seed_user(&db, "").await;
        let got = p
            .members(&[
                named.clone(),
                bare.clone(),
                oxb_kernel_core::ids::new_string(),
            ])
            .await;
        oxb_kernel_testkit::exec(
            &db,
            "DELETE FROM users WHERE id = $1::uuid",
            &[(&bare).into()],
        )
        .await;
        let got = got.unwrap();
        assert_eq!(got.len(), 2, "unknown ids are left out");
        assert!(got[&named].email.is_some());
        assert_eq!(got[&named].first_name.as_deref(), Some("Lan"));
        assert_eq!(got[&bare].email, None);
    }
}

mod unlink_identity {
    use crate::harness::*;
    use chrono::TimeZone;
    use oxb_kernel_core::codes;
    use oxb_mod_auth_port::UserIdentity;
    use oxb_mod_users::app::Repository;

    fn identity(user: &str, id: &str, provider: &str, email: Option<&str>, n: u32) -> UserIdentity {
        let at = chrono::Utc.with_ymd_and_hms(2026, 11, 1, 9, n, 0).unwrap();
        UserIdentity {
            id: id.to_owned(),
            user_id: user.to_owned(),
            provider: provider.to_owned(),
            provider_user_id: format!("{provider}-{id}"),
            email: email.map(str::to_owned),
            email_verified: true,
            refresh_token_enc: None,
            client_id: None,
            created_at: at,
            updated_at: at,
        }
    }

    async fn contact(db: &oxb_kernel_db::Db, id: &str) -> String {
        let u = oxb_mod_users::infra::PgStore
            .find_user(db.conn(), id)
            .await
            .unwrap()
            .unwrap();
        u.email
    }

    #[tokio::test]
    async fn unlink_identity_rules() {
        let Some((h, db)) = Harness::pg() else { return };
        // The fixed addresses below are unique in `users`: clear what an earlier run left.
        oxb_kernel_testkit::exec(
            &db,
            "DELETE FROM users WHERE email IN ('g@example.test', 'a@example.test')",
            &[],
        )
        .await;
        let id = oxb_kernel_testkit::seed_user(&db, &oxb_kernel_testkit::email("ul")).await;
        let put = |list: Vec<UserIdentity>| *h.accounts.identities.lock().unwrap() = list;

        // The only identity stays; another member's (or an unknown) one is not found.
        put(vec![identity(
            &id,
            "i1",
            "EMAIL",
            Some("a@example.test"),
            1,
        )]);
        let e = h.cases.unlink_identity(&id, "i1").await.unwrap_err();
        assert_eq!(e.code(), codes::LAST_IDENTITY);
        put(vec![
            identity(&id, "i1", "EMAIL", Some("a@example.test"), 1),
            identity("someone-else", "x9", "GOOGLE", Some("z@example.test"), 2),
        ]);
        let e = h.cases.unlink_identity(&id, "x9").await.unwrap_err();
        assert_eq!(e.code(), codes::NOT_FOUND);

        // Unlinking the email identity: users.email becomes the next contact address.
        put(vec![
            identity(&id, "i1", "EMAIL", Some("a@example.test"), 1),
            identity(&id, "i2", "GOOGLE", Some("g@example.test"), 2),
        ]);
        h.cases.unlink_identity(&id, "i1").await.unwrap();
        assert_eq!(contact(&db, &id).await, "g@example.test");
        assert_eq!(
            h.accounts.deleted_identities.lock().unwrap().as_slice(),
            ["i1"]
        );
        assert!(
            h.accounts
                .identity_locks
                .lock()
                .unwrap()
                .iter()
                .all(|u| *u == id)
        );
    }
}
