//! The use cases of the module on Postgres (`TEST_DATABASE_URL`, skipped when it is not set),
//! with the fakes of `harness` (ENG-440, ENG-442).

#![allow(clippy::unwrap_used, clippy::expect_used)]

mod harness;

mod admin_close_support_request {
    use crate::harness::Harness;

    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};
    use oxb_mod_support::app::{AdminCloseSupportRequestInput, Meta};

    use oxb_mod_users_port::support::SupportMember;

    fn input(id: &str, note: &str, reply: bool) -> AdminCloseSupportRequestInput {
        AdminCloseSupportRequestInput {
            id: id.into(),
            note: note.into(),
            reply_to_member: reply,
        }
    }

    #[tokio::test]
    async fn admin_close_support_request_rules() {
        // the audit opens a transaction: needs the test database
        let Some(h) = Harness::with_db() else { return };
        let c = &h.cases;
        let admin = oxb_kernel_core::ids::new_string();

        // unknown / malformed id is 404
        assert_eq!(
            c.admin_close_support_request(&admin, input("nope", "", false), Meta::default())
                .await
                .unwrap_err()
                .status(),
            404
        );
        assert_eq!(
            c.admin_close_support_request(
                &admin,
                input(&oxb_kernel_core::ids::new_string(), "", false),
                Meta::default()
            )
            .await
            .unwrap_err()
            .status(),
            404
        );

        // a reply needs a note, then a recipient
        let anon = h.request(None, None, SupportCategory::Bug);
        let e = c
            .admin_close_support_request(&admin, input(&anon.id, "  ", true), Meta::default())
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::NOTE_REQUIRED));
        let e = c
            .admin_close_support_request(&admin, input(&anon.id, "hello", true), Meta::default())
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::NO_RECIPIENT));
        let e = c
            .admin_close_support_request(
                &admin,
                input(&anon.id, &"n".repeat(2001), false),
                Meta::default(),
            )
            .await
            .unwrap_err();
        assert_eq!(e.code(), codes::VALIDATION_FAILED);
        assert_eq!(
            h.repo.rows.lock().unwrap()[0].status,
            SupportRequestStatus::Open,
            "refusals leave it open"
        );
        assert!(h.audit.events().is_empty());

        // closing without a reply: row closed, audit written with before and after, no mail
        let row = c
            .admin_close_support_request(
                &admin,
                input(&anon.id, " done ", false),
                Meta {
                    ip: "1.2.3.4".into(),
                    user_agent: "ua".into(),
                    request_id: "r1".into(),
                },
            )
            .await
            .unwrap();
        assert_eq!(row.request.status, SupportRequestStatus::Closed);
        assert_eq!(row.request.admin_note.as_deref(), Some("done"));
        assert_eq!(row.request.closed_by_id.as_deref(), Some(admin.as_str()));
        let ev = h.audit.events();
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].action, "support_request.close");
        assert_eq!(ev[0].entity_id.as_deref(), Some(anon.id.as_str()));
        assert_eq!(ev[0].before_state.as_ref().unwrap()["status"], "OPEN");
        assert_eq!(ev[0].after_state.as_ref().unwrap()["status"], "CLOSED");
        assert_eq!(ev[0].actor_ip.as_deref(), Some("1.2.3.4"));
        assert!(h.jobs("support.mail").is_empty());

        // closing again
        let e = c
            .admin_close_support_request(&admin, input(&anon.id, "", false), Meta::default())
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, codes::ALREADY_CLOSED));

        // a reply to the request's own address queues the reply mail in its language
        let mailed = h.request(None, Some("who@test.dev"), SupportCategory::Account);
        c.admin_close_support_request(
            &admin,
            input(&mailed.id, "we fixed it", true),
            Meta::default(),
        )
        .await
        .unwrap();
        let mails = h.jobs("support.mail");
        assert_eq!(mails.len(), 1);
        assert_eq!(mails[0]["template"], "support-request-reply");
        assert_eq!(mails[0]["to"], "who@test.dev");
        assert_eq!(mails[0]["data"]["note"], "we fixed it");
        assert_eq!(
            mails[0]["data"]["originalMessage"],
            "something is wrong here"
        );
        assert_eq!(mails[0]["data"]["locale"], "vi");

        // a signed-in request without an email replies to the account address
        let uid = oxb_kernel_core::ids::new_string();
        h.members.0.lock().unwrap().insert(
            uid.clone(),
            SupportMember {
                email: Some("acct@test.dev".into()),
                first_name: None,
            },
        );
        let member = h.request(Some(&uid), None, SupportCategory::Billing);
        c.admin_close_support_request(&admin, input(&member.id, "ok", true), Meta::default())
            .await
            .unwrap();
        assert_eq!(h.jobs("support.mail")[1]["to"], "acct@test.dev");
        assert_eq!(h.audit.events().len(), 3);
    }
}
