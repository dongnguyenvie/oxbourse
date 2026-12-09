//! The use cases of the module on Postgres (`TEST_DATABASE_URL`, skipped when it is not set),
//! with the fakes of `harness` (ENG-440, ENG-442).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod harness;

mod audience {
    use crate::harness::Harness;
    use chrono::{Duration, Utc};

    use oxb_kernel_core::enums::CampaignSegment;
    use oxb_mod_notifications::app::audience::audience_query;

    use oxb_mod_notifications::app::{ConsentRepository, Suppression, email_hash};
    use oxb_mod_notifications::domain::constants::DISPATCH_BATCH;
    use oxb_mod_notifications::infra::PgStore;
    use oxb_mod_users_port::notifications::{MailAudienceMember, MailAudienceQuery};

    #[tokio::test]
    async fn audience_rules() {
        let now = Utc::now();
        let q = |s| audience_query(s, now);
        assert_eq!(q(CampaignSegment::AllOptedIn), MailAudienceQuery::default());
        assert_eq!(
            q(CampaignSegment::Inactive14Days),
            MailAudienceQuery {
                inactive_before: Some(now - Duration::days(14)),
                ..MailAudienceQuery::default()
            }
        );
        assert_eq!(
            q(CampaignSegment::Inactive30Days).inactive_before,
            Some(now - Duration::days(30))
        );
        assert_eq!(
            q(CampaignSegment::OnboardingUnfinished),
            MailAudienceQuery {
                onboarding_created_before: Some(now - Duration::hours(24)),
                ..MailAudienceQuery::default()
            }
        );

        // the page skips a member without consent or with a suppressed address
        let Some(h) = Harness::with_db() else { return };
        let a = h.audience_member(true).await;
        let _no_consent = h.audience_member(false).await;
        let muted = h.audience_member(true).await;
        let d = h.audience_member(true).await;
        PgStore
            .add_suppression(
                h.db.conn(),
                &Suppression {
                    email_hash: email_hash(&muted.email),
                    reason: "BOUNCE".into(),
                    created_at: h.now(),
                },
            )
            .await
            .unwrap();
        let ids = |v: Vec<MailAudienceMember>| v.into_iter().map(|m| m.id).collect::<Vec<_>>();
        let mut want = vec![a.id.clone(), d.id.clone()];
        want.sort();
        let page = h
            .cases
            .audience_page(CampaignSegment::Inactive14Days, "", 10)
            .await
            .unwrap();
        assert_eq!(ids(page), want);
        // the segment filter reached the account side
        assert_eq!(
            h.world
                .queries
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .inactive_before,
            Some(h.now() - Duration::days(14))
        );
        // after_id continues, limit truncates
        let rest = h
            .cases
            .audience_page(CampaignSegment::AllOptedIn, &want[0], 10)
            .await
            .unwrap();
        assert_eq!(ids(rest), vec![want[1].clone()]);
        let one = h
            .cases
            .audience_page(CampaignSegment::AllOptedIn, "", 1)
            .await
            .unwrap();
        assert_eq!(one.len(), 1);

        // a full scan with few eligible members keeps scanning until the page is full
        let h = Harness::with_db().unwrap();
        for _ in 0..DISPATCH_BATCH {
            h.audience_member(false).await;
        }
        let x = h.audience_member(true).await;
        let y = h.audience_member(true).await;
        let mut want = vec![x.id, y.id];
        want.sort();
        let page = h
            .cases
            .audience_page(CampaignSegment::AllOptedIn, "", 2)
            .await
            .unwrap();
        assert_eq!(ids(page), want);
    }
}

mod audience_size {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::CampaignSegment;

    #[tokio::test]
    async fn audience_size_rules() {
        let Some(h) = Harness::with_db() else { return };
        assert_eq!(
            h.cases
                .admin_campaign_audience(CampaignSegment::AllOptedIn)
                .await
                .unwrap(),
            0
        );
        h.audience_member(true).await;
        h.audience_member(true).await;
        h.audience_member(false).await;
        // only the eligible members count
        assert_eq!(
            h.cases
                .admin_campaign_audience(CampaignSegment::AllOptedIn)
                .await
                .unwrap(),
            2
        );
        // a segment is a filter the account side applies
        h.cases
            .admin_campaign_audience(CampaignSegment::Inactive30Days)
            .await
            .unwrap();
        assert!(
            h.world
                .queries
                .lock()
                .unwrap()
                .last()
                .unwrap()
                .inactive_before
                .is_some()
        );
    }
}

mod campaign_finish {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::DeliveryRepository;
    use oxb_mod_notifications::infra::PgStore;

    #[tokio::test]
    async fn campaign_finish_rules() {
        let Some(h) = Harness::with_db() else { return };

        // nothing happens while a delivery is still QUEUED
        let c = h.campaign(CampaignStatus::Sending).await;
        let d = h.delivery(&c, &ids::new_string(), "QUEUED").await;
        h.cases.finish_if_done(&c.id).await.unwrap();
        let now = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(
            (now.status, now.finished_at),
            (CampaignStatus::Sending, None)
        );

        // once none is QUEUED the campaign is SENT with finished_at
        PgStore
            .settle_delivery(h.db.conn(), &d.id, "SENT")
            .await
            .unwrap();
        h.cases.finish_if_done(&c.id).await.unwrap();
        let done = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(done.status, CampaignStatus::Sent);
        assert_eq!(done.finished_at, Some(h.now()));

        // a campaign that is not SENDING is left alone
        for status in [
            CampaignStatus::Draft,
            CampaignStatus::Scheduled,
            CampaignStatus::Cancelled,
        ] {
            let c = h.campaign(status).await;
            h.cases.finish_if_done(&c.id).await.unwrap();
            let after = h.cases.find_campaign(&c.id).await.unwrap();
            assert_eq!((after.status, after.finished_at), (status, None));
        }
    }
}

mod cancel_campaign {
    use crate::harness::Harness;
    use chrono::TimeDelta;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    use oxb_mod_notifications::app::campaign::AdminMeta;

    #[tokio::test]
    async fn cancel_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let cancel = |id: String| {
            let h = &h;
            let actor = actor.clone();
            async move {
                h.cases
                    .admin_cancel_campaign(&actor, &id, AdminMeta::default())
                    .await
            }
        };

        // DRAFT goes to CANCELLED
        let draft = h.campaign(CampaignStatus::Draft).await;
        let v = cancel(draft.id.clone()).await.unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Cancelled);

        // SENDING / SENT / CANCELLED are CAMPAIGN_NOT_EDITABLE
        for status in [
            CampaignStatus::Sending,
            CampaignStatus::Sent,
            CampaignStatus::Cancelled,
        ] {
            let c = h.campaign(status).await;
            let e = cancel(c.id).await.unwrap_err();
            assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE, "{status:?}");
        }
        assert!(h.queue.cancelled.lock().unwrap().is_empty());

        // SCHEDULED goes back to DRAFT, clears scheduled_at and the job, and the queued dispatch
        // is cancelled
        let c = h.campaign(CampaignStatus::Draft).await;
        let at = h.now() + TimeDelta::hours(2);
        let sched = h
            .cases
            .admin_schedule_campaign(&actor, &c.id, at, AdminMeta::default())
            .await
            .unwrap();
        let job = sched.campaign.dispatch_job_id.clone().unwrap();
        assert_eq!(sched.campaign.scheduled_at, Some(at));
        let v = cancel(c.id.clone()).await.unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Draft);
        assert_eq!(v.campaign.scheduled_at, None);
        assert_eq!(v.campaign.dispatch_job_id, None);
        assert_eq!(h.queue.cancelled.lock().unwrap().as_slice(), [job]);

        // the audit trail: schedule, then the cancel with before and after status
        let last = h.audit.events().pop().unwrap();
        assert_eq!(last.action, "campaign.cancel");
        assert_eq!(
            last.before_state,
            Some(serde_json::json!({"status": "SCHEDULED"}))
        );
        assert_eq!(
            last.after_state,
            Some(serde_json::json!({"status": "DRAFT"}))
        );
    }
}

mod check_receipts {
    use crate::harness::{Harness, expo, tw};

    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::Repository;
    use oxb_mod_notifications::domain::jobs::{ReceiptsPayload, TicketRef};
    use oxb_mod_notifications::infra::PgStore;

    use std::sync::atomic::Ordering;

    #[tokio::test]
    async fn run_receipts_job() {
        let Some(h) = Harness::with_db() else { return };
        let user = ids::new_string();
        let (gone, kept) = (expo(), expo());
        for t in [&gone, &kept] {
            PgStore
                .upsert_token(h.db.conn(), &tw(&user, &ids::new_string(), t, h.now()))
                .await
                .unwrap();
        }
        let payload = ReceiptsPayload {
            tickets: vec![
                TicketRef {
                    id: "t-gone".into(),
                    token: gone.clone(),
                },
                TicketRef {
                    id: "t-kept".into(),
                    token: kept.clone(),
                },
            ],
        };

        // a failed fetch is retried and disables nothing
        h.push.fail_receipts.store(true, Ordering::SeqCst);
        assert!(h.cases.run_receipts(payload.clone()).await.is_err());
        assert_eq!(
            PgStore
                .active_tokens(h.db.conn(), &user)
                .await
                .unwrap()
                .len(),
            2
        );
        h.push.fail_receipts.store(false, Ordering::SeqCst);

        // all receipts ok: nothing changes
        h.cases.run_receipts(payload.clone()).await.unwrap();
        assert_eq!(
            PgStore
                .active_tokens(h.db.conn(), &user)
                .await
                .unwrap()
                .len(),
            2
        );

        // DeviceNotRegistered disables the token of that ticket only
        h.push.bad_receipts.lock().unwrap().insert("t-gone".into());
        h.cases.run_receipts(payload).await.unwrap();
        let active: Vec<_> = PgStore
            .active_tokens(h.db.conn(), &user)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(active, vec![kept]);
        assert_eq!(h.push.receipt_calls.load(Ordering::SeqCst), 3);
    }
}

mod create_campaign {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};
    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::campaign::AdminMeta;
    use oxb_mod_notifications::domain::campaign::{AUDIT_ENTITY_CAMPAIGN, CampaignContentRequest};

    pub fn content(name: &str) -> CampaignContentRequest {
        CampaignContentRequest {
            name: name.into(),
            segment: CampaignSegment::AllOptedIn,
            subject_en: "Subject en".into(),
            subject_vi: "Subject vi".into(),
            preview_en: String::new(),
            preview_vi: String::new(),
            body_en: "Body en".into(),
            body_vi: "Body vi".into(),
            cta_label_en: String::new(),
            cta_label_vi: String::new(),
            cta_url: String::new(),
        }
    }

    #[tokio::test]
    async fn create_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let mut input = content("  Spring  ");
        input.subject_en = "  Hello  ".into();
        input.cta_label_en = "   ".into();
        input.cta_url = " https://app.test/go ".into();
        let v = h
            .cases
            .admin_create_campaign(&actor, input, AdminMeta::default())
            .await
            .unwrap();
        let c = &v.campaign;
        // stored trimmed, a DRAFT created by the actor, blank call-to-action columns NULL
        assert_eq!(c.name, "Spring");
        assert_eq!(c.subject_en, "Hello");
        assert_eq!(c.status, CampaignStatus::Draft);
        assert_eq!(c.created_by_id.as_deref(), Some(actor.as_str()));
        assert_eq!(c.cta_label_en, None);
        assert_eq!(c.cta_label_vi, None);
        assert_eq!(c.cta_url.as_deref(), Some("https://app.test/go"));
        assert_eq!(v.stats.recipients, 0);
        // read back from the table
        let stored = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(&stored.name, "Spring");
        assert_eq!(stored.cta_label_vi, None);

        // one audit row campaign.create
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.create");
        assert_eq!(ev[0].entity_type, AUDIT_ENTITY_CAMPAIGN);
        assert_eq!(ev[0].entity_id.as_deref(), Some(c.id.as_str()));
        assert_eq!(ev[0].actor_id.map(|u| u.to_string()), Some(actor));
        assert!(ev[0].before_state.is_none());
    }
}

mod deliver_push {
    use crate::harness::{Harness, expo, tw};

    use oxb_kernel_core::enums::NotificationType;
    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::Repository;
    use oxb_mod_notifications::domain::constants::RECEIPTS_DELAY;
    use oxb_mod_notifications::domain::jobs::PushPayload;

    use oxb_mod_notifications::infra::PgStore;

    use std::sync::atomic::Ordering;

    struct Rig {
        h: Harness,
        recipient: String,
        job: PushPayload,
    }

    fn rig() -> Option<Rig> {
        let h = Harness::with_db()?;
        let (recipient, actor) = (h.active("vi"), h.active("en"));
        let job = PushPayload {
            kind: NotificationType::NewMessage,
            recipient_id: recipient.clone(),
            actor_id: actor,
            conversation_id: ids::new_string(),
            text: "hello".into(),
        };
        Some(Rig { h, recipient, job })
    }

    impl Rig {
        async fn token(&self) -> String {
            let t = expo();
            PgStore
                .upsert_token(
                    self.h.db.conn(),
                    &tw(&self.recipient, &ids::new_string(), &t, self.h.now()),
                )
                .await
                .unwrap();
            t
        }
        fn pushes(&self) -> usize {
            self.h.push.calls.load(Ordering::SeqCst)
        }
    }

    #[tokio::test]
    async fn run_push_job() {
        // gated: a recipient the world does not know gets nothing
        let Some(mut r) = rig() else { return };
        r.token().await;
        r.job.recipient_id = ids::new_string();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // the toggle is off
        let Some(r) = rig() else { return };
        r.token().await;
        PgStore
            .save_preferences(r.h.db.conn(), &r.recipient, Some(false), r.h.now())
            .await
            .unwrap();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // no token, and a stored token that is not an Expo token, send nothing
        let Some(r) = rig() else { return };
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        PgStore
            .upsert_token(
                r.h.db.conn(),
                &tw(
                    &r.recipient,
                    "dev",
                    &format!("not-an-expo-{}", ids::new_string()),
                    r.h.now(),
                ),
            )
            .await
            .unwrap();
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        assert_eq!(r.pushes(), 0);

        // valid tokens: one message each with the collapse id, the badge and the deep link; the
        // receipts check is scheduled 15 minutes later
        let Some(r) = rig() else { return };
        let (t1, t2) = (r.token().await, r.token().await);
        *r.h.world.unread.lock().unwrap() = 4;
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        let sent = r.h.push.sent();
        assert_eq!(sent.len(), 2);
        let mut to: Vec<_> = sent.iter().map(|m| m.to.clone()).collect();
        to.sort();
        let mut want = vec![t1.clone(), t2.clone()];
        want.sort();
        assert_eq!(to, want);
        for m in &sent {
            assert_eq!(m.collapse_id, r.job.conversation_id);
            assert_eq!(m.badge, Some(4));
            assert_eq!(m.sound, "default");
            assert!(!m.title.is_empty() && !m.body.is_empty());
            assert_eq!(m.data["conversationId"], r.job.conversation_id.as_str());
            assert!(
                m.data["url"]
                    .as_str()
                    .unwrap()
                    .contains(&r.job.conversation_id)
            );
        }
        let receipts = r.h.queue.named("notifications.receipts");
        assert_eq!(receipts.len(), 1);
        assert_eq!(receipts[0].opts.delay, Some(RECEIPTS_DELAY));
        assert_eq!(receipts[0].payload["tickets"].as_array().unwrap().len(), 2);

        // DeviceNotRegistered disables that token and only the live one is checked later
        let Some(r) = rig() else { return };
        let (dead, live) = (r.token().await, r.token().await);
        r.h.push.dead.lock().unwrap().insert(dead.clone());
        r.h.cases.run_push(r.job.clone()).await.unwrap();
        let active: Vec<_> = PgStore
            .active_tokens(r.h.db.conn(), &r.recipient)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(active, vec![live.clone()]);
        let receipts = r.h.queue.named("notifications.receipts");
        assert_eq!(receipts[0].payload["tickets"][0]["token"], live.as_str());
        assert_eq!(receipts[0].payload["tickets"].as_array().unwrap().len(), 1);

        // a send failure is an error the queue retries, and schedules nothing
        let Some(r) = rig() else { return };
        r.token().await;
        r.h.push.fail.store(true, Ordering::SeqCst);
        assert!(r.h.cases.run_push(r.job.clone()).await.is_err());
        assert!(r.h.queue.named("notifications.receipts").is_empty());
    }
}

mod dispatch_campaign {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::CampaignStatus;

    use oxb_mod_notifications::domain::constants::DISPATCH_BATCH;
    use oxb_mod_notifications::domain::jobs::{DispatchPayload, send_delay};

    #[tokio::test]
    async fn dispatch_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let run = |h: &Harness, id: &str| {
            let cases = h.cases.clone();
            let p = DispatchPayload {
                campaign_id: id.to_owned(),
            };
            async move { cases.run_dispatch_campaign(p).await }
        };

        // a cancelled or draft campaign is left alone
        for status in [
            CampaignStatus::Cancelled,
            CampaignStatus::Draft,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            run(&h, &c.id).await.unwrap();
            let after = h.cases.find_campaign(&c.id).await.unwrap();
            assert_eq!(after.status, status);
        }
        assert!(h.queue.named("marketing.send").is_empty());

        // an empty audience finishes the campaign at once
        let c = h.campaign(CampaignStatus::Scheduled).await;
        run(&h, &c.id).await.unwrap();
        let done = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(
            (done.status, done.recipient_count),
            (CampaignStatus::Sent, 0)
        );

        // one QUEUED delivery and one send job per eligible member, 10 per second apart
        let c = h.campaign(CampaignStatus::Scheduled).await;
        for _ in 0..3 {
            h.audience_member(true).await;
        }
        h.audience_member(false).await;
        run(&h, &c.id).await.unwrap();
        let after = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(after.status, CampaignStatus::Sending);
        assert_eq!(after.recipient_count, 3);
        assert!(after.started_at.is_some());
        let sends = h.queue.named("marketing.send");
        assert_eq!(sends.len(), 3);
        for (i, j) in sends.iter().enumerate() {
            assert_eq!(j.opts.delay, Some(send_delay(i)));
            let id = j.payload["deliveryId"].as_str().unwrap();
            assert_eq!(
                j.opts.dedupe_id.as_deref(),
                Some(format!("send-{id}").as_str())
            );
        }
        assert_eq!(h.cases.admin_campaign(&c.id).await.unwrap().stats.queued, 3);

        // running it again resumes: no second delivery per member
        run(&h, &c.id).await.unwrap();
        let s = h.cases.admin_campaign(&c.id).await.unwrap().stats;
        assert_eq!((s.recipients, s.queued), (3, 3));
    }

    #[tokio::test]
    async fn dispatch_batches_and_paces_across_batches() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Scheduled).await;
        let n = DISPATCH_BATCH + 1;
        for _ in 0..n {
            h.audience_member(true).await;
        }
        h.cases
            .run_dispatch_campaign(DispatchPayload {
                campaign_id: c.id.clone(),
            })
            .await
            .unwrap();
        let sends = h.queue.named("marketing.send");
        assert_eq!(sends.len(), n);
        // the pace continues across the batch boundary instead of restarting
        for (i, j) in sends.iter().enumerate() {
            assert_eq!(j.opts.delay, Some(send_delay(i)), "job {i}");
        }
        let after = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(usize::try_from(after.recipient_count).unwrap(), n);
    }
}

mod get_campaign {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn get_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        // an unknown or malformed id is CAMPAIGN_NOT_FOUND
        for id in [ids::new_string(), "nope".to_owned(), String::new()] {
            let e = h.cases.admin_campaign(&id).await.unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::CAMPAIGN_NOT_FOUND),
                "{id:?}"
            );
        }
        // a known one carries its delivery counts
        let c = h.campaign(CampaignStatus::Sending).await;
        let v = h.cases.admin_campaign(&c.id).await.unwrap();
        assert_eq!(v.campaign.id, c.id);
        assert_eq!(v.stats.recipients, 0);
        h.delivery(&c, &ids::new_string(), "QUEUED").await;
        h.delivery(&c, &ids::new_string(), "SENT").await;
        h.delivery(&c, &ids::new_string(), "SENT").await;
        h.delivery(&c, &ids::new_string(), "SKIPPED").await;
        h.delivery(&c, &ids::new_string(), "FAILED").await;
        let s = h.cases.admin_campaign(&c.id).await.unwrap().stats;
        assert_eq!(
            (
                s.recipients,
                s.queued,
                s.sent,
                s.skipped,
                s.failed,
                s.opened
            ),
            (5, 1, 2, 1, 1, 0)
        );
    }
}

mod get_consent {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::*;

    #[tokio::test]
    async fn marketing_consent_default() {
        let Some(h) = Harness::with_db() else { return };
        let uid = ids::new_string();
        // before a choice: opted out, no time, no source
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(
            c,
            ConsentState {
                opt_in: false,
                changed_at: None,
                source: None
            }
        );
        // then the stored row
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Onboarding,
                &Default::default(),
            )
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(c.opt_in);
        assert_eq!(c.source, Some(MarketingConsentSource::Onboarding));
        assert_eq!(c.changed_at, Some(h.now()));
    }
}

mod list_campaigns {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{PageInput, codes};

    #[tokio::test]
    async fn list_campaigns_rules() {
        let Some(h) = Harness::with_db() else { return };
        // other suites share the table, so the checks are about order and paging, not content
        let mine = [
            h.campaign(CampaignStatus::Draft).await.id,
            h.campaign(CampaignStatus::Draft).await.id,
            h.campaign(CampaignStatus::Draft).await.id,
        ];
        let page = |first: i64, after: Option<String>| {
            let h = &h;
            async move { h.cases.admin_campaigns(PageInput { first, after }).await }
        };

        // newest first, a page of first + 1 rows sets hasNextPage
        let p1 = page(2, None).await.unwrap();
        assert_eq!(p1.data.len(), 2);
        assert!(p1.page_info.has_next_page);
        let ids1: Vec<_> = p1.data.iter().map(|v| v.campaign.id.clone()).collect();
        assert!(ids1[0] > ids1[1]);
        assert!(mine.iter().all(|m| m <= &ids1[0]) || ids1[0] > mine[0]);

        // the next page continues below the last id
        let p2 = page(2, p1.page_info.end_cursor.clone()).await.unwrap();
        assert!(p2.page_info.has_previous_page);
        assert!(p2.data.iter().all(|v| v.campaign.id < ids1[1]));

        // first is capped at 100
        let big = page(1000, None).await.unwrap();
        assert!(big.data.len() <= 100);

        // a bad cursor is INVALID_CURSOR, an empty id inside a good one too
        for bad in [
            "not-a-cursor".to_owned(),
            oxb_kernel_core::paging::encode(&serde_json::json!({"id": ""})).unwrap(),
        ] {
            let e = page(10, Some(bad)).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (400, codes::INVALID_CURSOR));
        }
    }
}

mod listeners {
    use crate::harness::{Harness, expo, tw};

    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;
    use oxb_mod_notifications::app::Repository as _;

    use oxb_mod_notifications::infra::PgStore;

    async fn live(h: &Harness, uid: &str) -> usize {
        PgStore.active_tokens(h.db.conn(), uid).await.unwrap().len()
    }

    async fn two_devices(h: &Harness) -> String {
        let uid = ids::new_string();
        for dev in ["d1", "d2"] {
            PgStore
                .upsert_token(h.db.conn(), &tw(&uid, dev, &expo(), h.now()))
                .await
                .unwrap();
        }
        uid
    }

    #[tokio::test]
    async fn listeners_delete() {
        let Some(h) = Harness::with_db() else { return };

        // signedOut drops one device's tokens; a redelivery is a no-op
        let uid = two_devices(&h).await;
        h.cases.on_signed_out(&uid, "d1").await.unwrap();
        assert_eq!(live(&h, &uid).await, 1);
        h.cases.on_signed_out(&uid, "d1").await.unwrap();
        assert_eq!(live(&h, &uid).await, 1);

        // signedOutEverywhere (no device) and users.deleted drop all of them
        h.cases.on_signed_out(&uid, "").await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        let uid = two_devices(&h).await;
        h.cases.on_user_gone(&uid).await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        h.cases.on_user_gone(&uid).await.unwrap();

        // users.purged also drops preferences and the marketing consent
        let uid = two_devices(&h).await;
        PgStore
            .save_preferences(h.db.conn(), &uid, Some(false), h.now())
            .await
            .unwrap();
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Settings,
                &Default::default(),
            )
            .await
            .unwrap();
        h.cases.on_user_purged(&uid).await.unwrap();
        assert_eq!(live(&h, &uid).await, 0);
        assert!(
            PgStore
                .preferences(h.db.conn(), &uid)
                .await
                .unwrap()
                .is_none()
        );
        assert!(!h.cases.marketing_consent(&uid).await.unwrap().opt_in);
        assert!(
            h.cases
                .marketing_consent(&uid)
                .await
                .unwrap()
                .changed_at
                .is_none()
        );
        h.cases.on_user_purged(&uid).await.unwrap();
    }
}

mod preview_campaign {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    #[tokio::test]
    async fn preview_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Draft).await;
        let en = h.cases.admin_campaign_preview(&c.id, "en").await.unwrap();
        let vi = h.cases.admin_campaign_preview(&c.id, "vi").await.unwrap();
        // the subject is the localized one with {firstName} read as a stranger
        assert_eq!(en.subject, "Hello there");
        assert_eq!(vi.subject, "Chào bạn");
        assert!(en.html.contains("Body en") && vi.html.contains("Body vi"));
        // the unsubscribe link carries an inert test token, /vi-prefixed for vi
        assert!(en.html.contains("https://app.test/unsubscribe?token="));
        assert!(vi.html.contains("https://app.test/vi/unsubscribe?token="));
        // nothing was sent
        assert!(h.mailer.sent().is_empty());

        // an unknown campaign is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_campaign_preview(&ids::new_string(), "en")
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);
    }
}

mod provider_event {
    use crate::harness::{Harness, member};

    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;
    use oxb_kernel_testkit::fetch_i64;
    use oxb_mod_notifications::app::DeliveryRepository as _;

    use oxb_mod_notifications::app::set_consent::Meta;
    use oxb_mod_notifications::app::*;

    use oxb_mod_notifications::infra::PgStore;

    async fn suppressions(h: &Harness, email: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM email_suppressions WHERE email_hash = $1",
            &[email_hash(email).as_str().into()],
        )
        .await
    }

    async fn history(h: &Harness, uid: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
            &[uid.into()],
        )
        .await
    }

    /// A member who opted in, known to the users fake under `email`.
    async fn opted_in(h: &Harness, email: &str) -> String {
        let uid = ids::new_string();
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, email, "en"));
        h.cases
            .set_marketing_consent(
                &uid,
                true,
                MarketingConsentSource::Settings,
                &Meta::default(),
            )
            .await
            .unwrap();
        uid
    }

    fn event(kind: &str, email: &str, message_id: &str) -> ProviderEvent {
        ProviderEvent {
            kind: kind.into(),
            email: email.into(),
            message_id: message_id.into(),
        }
    }

    #[tokio::test]
    async fn provider_event_rules() {
        let Some(h) = Harness::with_db() else { return };

        // a bounce suppresses the lowercased address once and opts the member out (BOUNCE)
        let addr = format!("Bounce-{}@Example.Test", ids::new_string());
        let uid = opted_in(&h, &addr).await;
        h.cases
            .provider_event(&event("bounce", &format!(" {addr} "), ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        assert_eq!(email_hash(&addr), email_hash(&addr.to_lowercase()));
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(!c.opt_in);
        assert_eq!(c.source, Some(MarketingConsentSource::Bounce));

        // a repeat adds neither a second suppression nor a second history row
        let after_first = history(&h, &uid).await;
        h.cases
            .provider_event(&event("bounce", &addr, ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        assert_eq!(history(&h, &uid).await, after_first);

        // a complaint opts out with COMPLAINT
        let addr2 = format!("complaint-{}@example.test", ids::new_string());
        let uid2 = opted_in(&h, &addr2).await;
        h.cases
            .provider_event(&event("complaint", &addr2, ""))
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid2).await.unwrap();
        assert_eq!(
            (c.opt_in, c.source),
            (false, Some(MarketingConsentSource::Complaint))
        );

        // an address no member owns is only suppressed
        let stranger = format!("nobody-{}@example.test", ids::new_string());
        h.cases
            .provider_event(&event("bounce", &stranger, ""))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &stranger).await, 1);

        // an event with neither address nor delivery does nothing
        h.cases
            .provider_event(&event("bounce", "", "<none>"))
            .await
            .unwrap();
    }

    #[tokio::test]
    async fn provider_event_finds_the_address_through_the_delivery_and_marks_opens() {
        use oxb_kernel_core::enums::CampaignStatus;
        let Some(h) = Harness::with_db() else { return };
        let addr = format!("via-{}@example.test", ids::new_string());
        let uid = opted_in(&h, &addr).await;
        let camp = h.campaign(CampaignStatus::Sending).await;
        let d = h.delivery(&camp, &uid, "QUEUED").await;
        let mid = format!("<{}@mail>", ids::new_string());
        PgStore
            .mark_sent(h.db.conn(), &d.id, &mid, "en", h.now())
            .await
            .unwrap();

        // an open sets opened_at once (a later open keeps the first time)
        h.cases
            .provider_event(&event("open", "", &mid))
            .await
            .unwrap();
        let first = PgStore
            .find_delivery(h.db.conn(), &d.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.opened_at, Some(h.now()));
        h.set_now(h.now() + chrono::TimeDelta::hours(1));
        h.cases
            .provider_event(&event("open", "", &mid))
            .await
            .unwrap();
        let again = PgStore
            .find_delivery(h.db.conn(), &d.id)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(again.opened_at, first.opened_at);

        // an open without a message id is ignored
        h.cases
            .provider_event(&event("open", "", ""))
            .await
            .unwrap();

        // a bounce with no address finds it through the delivery's member
        h.cases
            .provider_event(&event("bounce", "", &mid))
            .await
            .unwrap();
        assert_eq!(suppressions(&h, &addr).await, 1);
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(c.source, Some(MarketingConsentSource::Bounce));
    }
}

mod purge_stale_tokens {
    use crate::harness::{Harness, expo, tw};
    use chrono::{TimeDelta, TimeZone, Utc};

    use oxb_kernel_core::ids;
    use oxb_mod_notifications::app::Repository as _;

    use oxb_mod_notifications::infra::PgStore;

    #[tokio::test]
    async fn purge_stale_tokens_job() {
        let Some(h) = Harness::with_db() else { return };
        // a clock in 2020 keeps the delete to this test's own rows
        let today = Utc.with_ymd_and_hms(2020, 1, 1, 12, 0, 0).unwrap();
        h.set_now(today);
        let uid = ids::new_string();
        let (old, edge, fresh) = (expo(), expo(), expo());
        for (dev, tok, age) in [("d1", &old, 91), ("d2", &edge, 89), ("d3", &fresh, 1)] {
            PgStore
                .upsert_token(
                    h.db.conn(),
                    &tw(&uid, dev, tok, today - TimeDelta::days(age)),
                )
                .await
                .unwrap();
        }
        h.cases.run_purge_stale_tokens().await.unwrap();
        let left: Vec<String> = PgStore
            .active_tokens(h.db.conn(), &uid)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(left.len(), 2);
        assert!(left.contains(&edge) && left.contains(&fresh) && !left.contains(&old));
        // idempotent
        h.cases.run_purge_stale_tokens().await.unwrap();
        assert_eq!(
            PgStore
                .active_tokens(h.db.conn(), &uid)
                .await
                .unwrap()
                .len(),
            2
        );
    }
}

mod register_push_token {
    use crate::harness::{Harness, account, expo};
    use chrono::Duration;
    use oxb_kernel_core::ids;

    use oxb_mod_notifications::app::Repository;
    use oxb_mod_notifications::app::*;

    use oxb_mod_notifications::infra::PgStore;

    fn input(token: &str, device: &str) -> RegisterPushTokenInput {
        RegisterPushTokenInput {
            token: token.to_owned(),
            device_id: device.to_owned(),
            platform: "IOS",
        }
    }

    #[tokio::test]
    async fn register_push_token_repo() {
        let Some(h) = Harness::with_db() else { return };
        let tokens = |u: String| {
            let db = h.db.clone();
            async move { PgStore.active_tokens(db.conn(), &u).await.unwrap() }
        };

        // not an Expo token
        let u1 = ids::new_string();
        assert!(
            h.cases
                .register_push_token(&u1, input("nope", "d1"))
                .await
                .is_err()
        );
        assert!(tokens(u1.clone()).await.is_empty());

        // stores the token with the member's locale
        h.world
            .accounts
            .lock()
            .unwrap()
            .insert(u1.clone(), account("vi"));
        let t1 = expo();
        h.cases
            .register_push_token(&u1, input(&t1, "d1"))
            .await
            .unwrap();
        let got = tokens(u1.clone()).await;
        assert_eq!(
            (got.len(), got[0].token.as_str(), got[0].locale.as_str()),
            (1, t1.as_str(), "vi")
        );
        assert_eq!(
            (got[0].device_id.as_str(), got[0].platform.as_str()),
            ("d1", "IOS")
        );
        // any other locale reads "en", like an unknown member
        let fr = ids::new_string();
        h.world
            .accounts
            .lock()
            .unwrap()
            .insert(fr.clone(), account("fr"));
        h.cases
            .register_push_token(&fr, input(&expo(), "d"))
            .await
            .unwrap();
        assert_eq!(tokens(fr).await[0].locale, "en");
        let stranger = ids::new_string();
        h.cases
            .register_push_token(&stranger, input(&expo(), "d"))
            .await
            .unwrap();
        assert_eq!(tokens(stranger).await[0].locale, "en");

        // the same (user, device) with a new token updates the row, not a second one
        let t2 = expo();
        h.set_now(h.now() + Duration::hours(1));
        h.cases
            .register_push_token(&u1, input(&t2, "d1"))
            .await
            .unwrap();
        let got = tokens(u1.clone()).await;
        assert_eq!((got.len(), got[0].token.as_str()), (1, t2.as_str()));

        // a token another member holds moves to the new member
        let u2 = ids::new_string();
        h.cases
            .register_push_token(&u2, input(&t2, "d9"))
            .await
            .unwrap();
        assert!(tokens(u1.clone()).await.is_empty());
        assert_eq!(tokens(u2.clone()).await[0].token, t2);

        // a token on another device of the same member moves to this device
        h.cases
            .register_push_token(&u2, input(&t2, "d10"))
            .await
            .unwrap();
        let got = tokens(u2.clone()).await;
        assert_eq!((got.len(), got[0].device_id.as_str()), (1, "d10"));

        // a disabled token is enabled again by registering it
        PgStore
            .disable_tokens(h.db.conn(), std::slice::from_ref(&t2), h.now())
            .await
            .unwrap();
        assert!(tokens(u2.clone()).await.is_empty());
        h.cases
            .register_push_token(&u2, input(&t2, "d10"))
            .await
            .unwrap();
        assert_eq!(tokens(u2).await.len(), 1);
    }
}

mod schedule_campaign {
    use crate::harness::Harness;
    use chrono::{DateTime, Duration, Utc};

    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};
    use oxb_kernel_testkit::QueueFail;

    use oxb_mod_notifications::app::campaign::AdminMeta;

    #[tokio::test]
    async fn schedule_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();
        let now = h.now();
        let sched = |id: String, at: DateTime<Utc>| {
            let h = &h;
            let actor = actor.clone();
            async move {
                h.cases
                    .admin_schedule_campaign(&actor, &id, at, AdminMeta::default())
                    .await
            }
        };

        // only a draft schedules
        for status in [
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            let e = sched(c.id, now + Duration::hours(1)).await.unwrap_err();
            assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE, "{status:?}");
        }

        // more than a minute in the past, or past 30 days ahead, is INVALID_SCHEDULE
        let c = h.campaign(CampaignStatus::Draft).await;
        for at in [now - Duration::minutes(2), now + Duration::days(31)] {
            let e = sched(c.id.clone(), at).await.unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::INVALID_SCHEDULE),
                "{at}"
            );
        }
        assert!(h.queue.named("marketing.dispatch").is_empty());

        // a send time inside the minute of slack is stored as now and runs at once
        let v = sched(c.id.clone(), now - Duration::seconds(30))
            .await
            .unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Scheduled);
        assert_eq!(v.campaign.scheduled_at, Some(now));
        assert_eq!(
            h.queue.named("marketing.dispatch")[0].opts.delay,
            Some(std::time::Duration::ZERO)
        );

        // the dispatch job id is campaign-<id>-<unix ms>, delayed to the send time
        let c = h.campaign(CampaignStatus::Draft).await;
        let at = now + Duration::hours(3);
        let v = sched(c.id.clone(), at).await.unwrap();
        let job_id = format!("campaign-{}-{}", c.id, at.timestamp_millis());
        assert_eq!(v.campaign.dispatch_job_id.as_deref(), Some(job_id.as_str()));
        let job = h.queue.named("marketing.dispatch").pop().unwrap();
        assert_eq!(job.opts.dedupe_id.as_deref(), Some(job_id.as_str()));
        assert_eq!(
            job.opts.delay,
            Some(std::time::Duration::from_secs(3 * 3600))
        );
        assert_eq!(job.payload, serde_json::json!({"campaignId": c.id}));
        let ev = h.audit.events().pop().unwrap();
        assert_eq!(ev.action, "campaign.schedule");

        // the campaign left DRAFT, so a second schedule loses
        let e = sched(c.id.clone(), at).await.unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_EDITABLE);
        assert_eq!(h.queue.named("marketing.dispatch").len(), 2);

        // a queue that is down puts the draft back, so the admin can retry
        let c = h.campaign(CampaignStatus::Draft).await;
        h.queue.set_fail(QueueFail::Always);
        let e = sched(c.id.clone(), at).await.unwrap_err();
        assert_eq!(e.status(), 500);
        let back = h.cases.find_campaign(&c.id).await.unwrap();
        assert_eq!(back.status, CampaignStatus::Draft);
        assert_eq!((back.scheduled_at, back.dispatch_job_id), (None, None));
    }
}

mod send_campaign {
    use crate::harness::{Harness, member};
    use chrono::{Duration, Utc};

    use oxb_infra_queue::{Job, JobError};
    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::ids;
    use oxb_mod_notifications::app::campaign_props::query_escape;
    use oxb_mod_notifications::app::unsubscribe::sign_unsubscribe_token;
    use oxb_mod_notifications::app::{
        ConsentRepository, DeliveryRepository, Suppression, email_hash,
    };
    use oxb_mod_notifications::domain::campaign::Campaign;

    use oxb_mod_notifications::domain::jobs::{SEND_ATTEMPTS, SendPayload};
    use oxb_mod_notifications::infra::PgStore;
    use oxb_mod_users_port::notifications::MailMember;
    use std::sync::atomic::Ordering;

    fn job(attempt: u32) -> Job {
        Job {
            id: "j".into(),
            name: "marketing.send".into(),
            payload: serde_json::Value::Null,
            attempt,
            enqueued_at: Utc::now(),
        }
    }

    /// A SENDING campaign, a mailable opted-in member and a QUEUED delivery to them.
    async fn ready(h: &Harness) -> (Campaign, String, String, String) {
        let c = h.campaign(CampaignStatus::Sending).await;
        let uid = ids::new_string();
        let email = format!("{uid}@send.dev");
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, &email, "en"));
        h.opt_in(&uid).await;
        let d = h.delivery(&c, &uid, "QUEUED").await;
        (c, uid, email, d.id)
    }

    async fn status(h: &Harness, delivery: &str) -> String {
        PgStore
            .find_delivery(h.db.conn(), delivery)
            .await
            .unwrap()
            .unwrap()
            .status
    }

    async fn run(h: &Harness, delivery: &str, attempt: u32) -> Result<(), JobError> {
        h.cases
            .run_send_campaign(
                SendPayload {
                    delivery_id: delivery.to_owned(),
                },
                &job(attempt),
            )
            .await
    }

    #[tokio::test]
    async fn send_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };

        // an unknown delivery is nothing to do
        run(&h, &ids::new_string(), 1).await.unwrap();

        // skipped: no consent, suppressed address, inactive / deleted / .invalid / banned member
        let (_, uid, _, d) = ready(&h).await;
        h.world.members.lock().unwrap().remove(&uid);
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        let (_, uid, _, d) = ready(&h).await;
        h.cases
            .set_marketing_consent(
                &uid,
                false,
                oxb_kernel_core::enums::MarketingConsentSource::Settings,
                &oxb_mod_notifications::app::Meta::default(),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        let (_, _, email, d) = ready(&h).await;
        PgStore
            .add_suppression(
                h.db.conn(),
                &Suppression {
                    email_hash: email_hash(&email),
                    reason: "COMPLAINT".into(),
                    created_at: h.now(),
                },
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");

        type Edit = fn(&mut MailMember);
        let edits: [Edit; 4] = [
            |m| m.is_active = false,
            |m| m.deleted_at = Some(Utc::now()),
            |m| m.email = format!("x{}@gone.invalid", m.id),
            |m| m.status = "BANNED".into(),
        ];
        for edit in edits {
            let (_, uid, _, d) = ready(&h).await;
            edit(h.world.members.lock().unwrap().get_mut(&uid).unwrap());
            run(&h, &d, 1).await.unwrap();
            assert_eq!(status(&h, &d).await, "SKIPPED");
        }
        assert!(h.mailer.sent().is_empty());

        // inside the 7-day frequency cap: skipped; outside it: sent
        let (_, uid, _, d) = ready(&h).await;
        let other = h.campaign(CampaignStatus::Sent).await;
        let prior = h.delivery(&other, &uid, "QUEUED").await;
        PgStore
            .mark_sent(
                h.db.conn(),
                &prior.id,
                "m@x",
                "en",
                h.now() - Duration::days(6),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SKIPPED");
        let (_, uid, _, d) = ready(&h).await;
        let other = h.campaign(CampaignStatus::Sent).await;
        let prior = h.delivery(&other, &uid, "QUEUED").await;
        PgStore
            .mark_sent(
                h.db.conn(),
                &prior.id,
                "m@x",
                "en",
                h.now() - Duration::days(8),
            )
            .await
            .unwrap();
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SENT");
        h.mailer.fail.store(false, Ordering::SeqCst);
    }

    #[tokio::test]
    async fn send_campaign_mail_and_failures() {
        let Some(h) = Harness::with_db() else { return };

        // sent: the member's copy with Message-ID, List-Unsubscribe and One-Click headers
        let (c, uid, email, d) = ready(&h).await;
        run(&h, &d, 1).await.unwrap();
        assert_eq!(status(&h, &d).await, "SENT");
        let sent = h.mailer.to(&email);
        assert_eq!(sent.len(), 1);
        let m = &sent[0];
        assert_eq!(m.from, "Boilerplate <news@test.dev>");
        assert_eq!(m.subject, "Hello Ann");
        let token = sign_unsubscribe_token("unsub-secret-unit-tests", &uid);
        let stored = PgStore
            .find_delivery(h.db.conn(), &d)
            .await
            .unwrap()
            .unwrap();
        let mid = stored.message_id.unwrap();
        assert!(mid.ends_with("@test.dev"));
        assert_eq!(m.headers["Message-ID"], format!("<{mid}>"));
        assert_eq!(
            m.headers["List-Unsubscribe"],
            format!(
                "<https://api.test/v1/email/unsubscribe?token={}>",
                query_escape(&token)
            )
        );
        assert_eq!(
            m.headers["List-Unsubscribe-Post"],
            "List-Unsubscribe=One-Click"
        );
        // the last QUEUED delivery settled, so the campaign is SENT
        assert_eq!(
            h.cases.find_campaign(&c.id).await.unwrap().status,
            CampaignStatus::Sent
        );
        // a repeat of a settled delivery sends nothing
        run(&h, &d, 2).await.unwrap();
        assert_eq!(h.mailer.to(&email).len(), 1);

        // a send error retries until attempt 5, then the delivery is FAILED
        let (_, _, email, d) = ready(&h).await;
        h.mailer.fail.store(true, Ordering::SeqCst);
        for attempt in 1..SEND_ATTEMPTS {
            assert!(run(&h, &d, attempt).await.is_err(), "attempt {attempt}");
            assert_eq!(status(&h, &d).await, "QUEUED");
        }
        run(&h, &d, SEND_ATTEMPTS).await.unwrap();
        assert_eq!(status(&h, &d).await, "FAILED");
        h.mailer.fail.store(false, Ordering::SeqCst);
        assert!(h.mailer.to(&email).is_empty());
    }
}

mod set_consent {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::ids;
    use oxb_kernel_testkit::{fetch_i64, fetch_string};

    use oxb_mod_notifications::app::*;

    async fn events(h: &Harness, uid: &str) -> i64 {
        fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
            &[uid.into()],
        )
        .await
    }

    #[tokio::test]
    async fn set_marketing_consent_repo() {
        let Some(h) = Harness::with_db() else { return };
        let uid = ids::new_string();
        let none = Meta::default();

        // a first opt-out is a no-op: no row, no event
        let c = h
            .cases
            .set_marketing_consent(&uid, false, MarketingConsentSource::Settings, &none)
            .await
            .unwrap();
        assert!(!c.opt_in && c.changed_at.is_none());
        assert_eq!(events(&h, &uid).await, 0);

        // opt-in writes the row and one event; ip and user agent are NULL when unset
        let c = h
            .cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Settings, &none)
            .await
            .unwrap();
        assert!(c.opt_in);
        assert_eq!(events(&h, &uid).await, 1);
        let ip_null = fetch_i64(
            &h.db,
            "SELECT count(*) FROM marketing_consent_events \
             WHERE user_id = $1::uuid AND ip IS NULL AND user_agent IS NULL",
            &[uid.as_str().into()],
        )
        .await;
        assert_eq!(ip_null, 1);

        // the same state again is a no-op, whatever the source or client
        let meta = Meta {
            ip: "203.0.113.9".into(),
            user_agent: "ua/1".into(),
        };
        h.set_now(h.now() + chrono::TimeDelta::minutes(5));
        let again = h
            .cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Onboarding, &meta)
            .await
            .unwrap();
        assert_eq!(again.changed_at, c.changed_at);
        assert_eq!(events(&h, &uid).await, 1);

        // a change stores the client's ip and user agent
        h.cases
            .set_marketing_consent(&uid, false, MarketingConsentSource::OneClick, &meta)
            .await
            .unwrap();
        assert_eq!(events(&h, &uid).await, 2);
        let ua = fetch_string(
            &h.db,
            "SELECT user_agent FROM marketing_consent_events \
             WHERE user_id = $1::uuid AND opt_in = false",
            &[uid.as_str().into()],
        )
        .await;
        assert_eq!(ua, "ua/1");
        let now = h.cases.marketing_consent(&uid).await.unwrap();
        assert_eq!(now.source, Some(MarketingConsentSource::OneClick));
    }
}

mod test_send_campaign {
    use crate::harness::Harness;

    use oxb_kernel_core::enums::CampaignStatus;
    use oxb_kernel_core::{codes, ids};

    use oxb_mod_notifications::app::campaign::AdminMeta;

    #[tokio::test]
    async fn test_send_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let c = h.campaign(CampaignStatus::Draft).await;
        let admin = ids::new_string();

        // an admin without an address is NO_TEST_RECIPIENT, and nothing is sent or audited
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &c.id, "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::NO_TEST_RECIPIENT));
        h.world
            .admins
            .lock()
            .unwrap()
            .insert(admin.clone(), String::new());
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &c.id, "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::NO_TEST_RECIPIENT);
        assert!(h.mailer.sent().is_empty() && h.audit.events().is_empty());

        // an unknown campaign is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_test_send_campaign(&admin, &ids::new_string(), "en", AdminMeta::default())
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);

        // the mail goes to the admin's address from the marketing sender with a [TEST] subject
        h.world
            .admins
            .lock()
            .unwrap()
            .insert(admin.clone(), "boss@test.dev".into());
        h.cases
            .admin_test_send_campaign(&admin, &c.id, "vi", AdminMeta::default())
            .await
            .unwrap();
        let sent = h.mailer.sent();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].to, vec!["boss@test.dev".to_owned()]);
        assert_eq!(sent[0].from, "Boilerplate <news@test.dev>");
        assert_eq!(sent[0].subject, "[TEST] Chào bạn");
        assert!(sent[0].html.contains("/vi/unsubscribe?token="));

        // audit campaign.test_send with the locale
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.test_send");
        assert_eq!(ev[0].after_state, Some(serde_json::json!({"locale": "vi"})));
    }
}

mod unsubscribe {
    use crate::harness::{Harness, member};

    use oxb_kernel_core::enums::MarketingConsentSource;
    use oxb_kernel_core::{codes, ids};
    use oxb_kernel_testkit::fetch_i64;

    use oxb_mod_notifications::app::set_consent::Meta;
    use oxb_mod_notifications::app::*;

    #[tokio::test]
    async fn unsubscribe_use_case() {
        let Some(h) = Harness::with_db() else { return };
        let key = "unsub-secret-unit-tests";
        let meta = Meta::default();
        let src = MarketingConsentSource::UnsubscribeLink;

        // a bad token is 400 INVALID_UNSUBSCRIBE_TOKEN
        let e = h
            .cases
            .unsubscribe("bad.token", src, &meta)
            .await
            .unwrap_err();
        assert_eq!(
            (e.status(), e.code()),
            (400, codes::INVALID_UNSUBSCRIBE_TOKEN)
        );

        // a non-uuid member and an unknown member change nothing
        let odd = sign_unsubscribe_token(key, "not-a-uuid");
        h.cases.unsubscribe(&odd, src, &meta).await.unwrap();
        let ghost = ids::new_string();
        h.cases
            .unsubscribe(&sign_unsubscribe_token(key, &ghost), src, &meta)
            .await
            .unwrap();
        let events = |u: &str| {
            let db = h.db.clone();
            let u = u.to_owned();
            async move {
                fetch_i64(
                    &db,
                    "SELECT count(*) FROM marketing_consent_events WHERE user_id = $1::uuid",
                    &[u.as_str().into()],
                )
                .await
            }
        };
        assert_eq!(events(&ghost).await, 0);

        // a valid token opts the member out with source UNSUBSCRIBE_LINK
        let uid = ids::new_string();
        h.world
            .members
            .lock()
            .unwrap()
            .insert(uid.clone(), member(&uid, "u@x.dev", "en"));
        h.cases
            .set_marketing_consent(&uid, true, MarketingConsentSource::Settings, &meta)
            .await
            .unwrap();
        h.cases
            .unsubscribe(&sign_unsubscribe_token(key, &uid), src, &meta)
            .await
            .unwrap();
        let c = h.cases.marketing_consent(&uid).await.unwrap();
        assert!(!c.opt_in);
        assert_eq!(c.source, Some(src));
    }
}

mod update_campaign {
    use crate::harness::Harness;
    use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};
    use oxb_kernel_core::{codes, ids};

    use oxb_mod_notifications::app::campaign::AdminMeta;

    use oxb_mod_notifications::domain::campaign::CampaignContentRequest;

    pub fn content(name: &str) -> CampaignContentRequest {
        CampaignContentRequest {
            name: name.into(),
            segment: CampaignSegment::AllOptedIn,
            subject_en: "Subject en".into(),
            subject_vi: "Subject vi".into(),
            preview_en: String::new(),
            preview_vi: String::new(),
            body_en: "Body en".into(),
            body_vi: "Body vi".into(),
            cta_label_en: String::new(),
            cta_label_vi: String::new(),
            cta_url: String::new(),
        }
    }

    #[tokio::test]
    async fn update_campaign_rules() {
        let Some(h) = Harness::with_db() else { return };
        let actor = ids::new_string();

        // a non-draft campaign is CAMPAIGN_NOT_EDITABLE
        for status in [
            CampaignStatus::Scheduled,
            CampaignStatus::Sending,
            CampaignStatus::Sent,
        ] {
            let c = h.campaign(status).await;
            let e = h
                .cases
                .admin_update_campaign(&actor, &c.id, content("x"), AdminMeta::default())
                .await
                .unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, codes::CAMPAIGN_NOT_EDITABLE),
                "{status:?}"
            );
        }
        assert!(h.audit.events().is_empty());

        // an unknown id is CAMPAIGN_NOT_FOUND
        let e = h
            .cases
            .admin_update_campaign(
                &actor,
                &ids::new_string(),
                content("x"),
                AdminMeta::default(),
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::CAMPAIGN_NOT_FOUND);

        // a draft keeps its status and takes the trimmed content
        let c = h.campaign(CampaignStatus::Draft).await;
        let mut input = content("  Renamed ");
        input.segment = CampaignSegment::Inactive30Days;
        input.body_vi = "  Nội dung  ".into();
        let v = h
            .cases
            .admin_update_campaign(&actor, &c.id, input, AdminMeta::default())
            .await
            .unwrap();
        assert_eq!(v.campaign.status, CampaignStatus::Draft);
        assert_eq!(v.campaign.name, "Renamed");
        assert_eq!(v.campaign.body_vi, "Nội dung");
        assert_eq!(v.campaign.segment, CampaignSegment::Inactive30Days);

        // audit campaign.update carries before and after
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "campaign.update");
        assert_eq!(
            ev[0].before_state,
            Some(serde_json::json!({"name": "Spring", "segment": "ALL_OPTED_IN"}))
        );
        assert_eq!(
            ev[0].after_state,
            Some(serde_json::json!({"name": "Renamed", "segment": "INACTIVE_30_DAYS"}))
        );
    }
}

mod update_notification_preferences {
    use crate::harness::Harness;
    use chrono::Duration;
    use oxb_kernel_core::ids;

    #[tokio::test]
    async fn update_preferences_repo() {
        let Some(h) = Harness::with_db() else { return };
        let u = ids::new_string();

        // a member who never changed them has every toggle on
        let p = h.cases.notification_preferences(&u).await.unwrap();
        assert!(p.new_message);
        assert!(p.updated_at.is_none());

        // an empty body inserts the row with the defaults and stamps updated_at
        let p = h
            .cases
            .update_notification_preferences(&u, None)
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (true, Some(h.now())));

        // a set toggle is stored; the second write updates the same row
        h.set_now(h.now() + Duration::minutes(5));
        let p = h
            .cases
            .update_notification_preferences(&u, Some(false))
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (false, Some(h.now())));
        assert!(p.created_at.is_some());

        // an empty body keeps the toggle and stamps updated_at again
        h.set_now(h.now() + Duration::minutes(5));
        let p = h
            .cases
            .update_notification_preferences(&u, None)
            .await
            .unwrap();
        assert_eq!((p.new_message, p.updated_at), (false, Some(h.now())));
        let p = h
            .cases
            .update_notification_preferences(&u, Some(true))
            .await
            .unwrap();
        assert!(p.new_message);
    }
}
