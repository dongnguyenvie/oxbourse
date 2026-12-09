use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::enums::SupportRequestStatus;
use oxb_kernel_core::{AppError, codes};
use serde_json::json;
use uuid::Uuid;

use super::{Row, UseCases};
use crate::domain::{
    AUDIT_ACTION_CLOSE, AUDIT_ENTITY_SUPPORT_REQUEST, NOTE_MAX, already_closed, no_recipient,
    not_found, note_required,
};

/// What `adminCloseSupportRequest` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdminCloseSupportRequestInput {
    pub id: String,
    pub note: String,
    pub reply_to_member: bool,
}

/// The client of an admin request, for the audit log.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Meta {
    pub ip: String,
    pub user_agent: String,
    pub request_id: String,
}

impl UseCases {
    /// Closes a request (APP-20) and audits it. A reply needs a note and a recipient.
    pub async fn admin_close_support_request(
        &self,
        actor_id: &str,
        input: AdminCloseSupportRequestInput,
        meta: Meta,
    ) -> Result<Row, AppError> {
        if !oxb_kernel_core::ids::valid(&input.id) {
            return Err(not_found());
        }
        let existing = self
            .repo
            .find(self.db.conn(), &input.id)
            .await?
            .ok_or_else(not_found)?;
        if existing.status == SupportRequestStatus::Closed {
            return Err(already_closed());
        }
        let note = input.note.trim().to_owned();
        if note.chars().count() > NOTE_MAX {
            return Err(AppError::bad_request(
                codes::VALIDATION_FAILED,
                "note is too long",
            ));
        }
        let mut reply_to = String::new();
        if input.reply_to_member {
            if note.is_empty() {
                return Err(note_required());
            }
            if let Some(e) = &existing.email {
                reply_to = e.clone();
            } else if let Some(e) = self.member_of(&existing).await.and_then(|m| m.email) {
                reply_to = e;
            }
            if reply_to.is_empty() {
                return Err(no_recipient());
            }
        }
        let note_opt = (!note.is_empty()).then_some(note.as_str());
        let won = self
            .repo
            .close(
                self.db.conn(),
                &input.id,
                actor_id,
                note_opt,
                self.clock.now(),
            )
            .await?;
        if !won {
            return Err(already_closed());
        }
        self.audit_close(actor_id, &input.id, &existing.status, meta)
            .await;
        if !reply_to.is_empty() {
            self.mail_reply(
                &reply_to,
                &note,
                &existing.message,
                existing.locale.as_deref(),
            )
            .await;
        }
        self.load_row(&input.id).await
    }

    /// Writes the audit event; a failure is logged, never fails the close.
    async fn audit_close(
        &self,
        actor_id: &str,
        id: &str,
        before: &SupportRequestStatus,
        meta: Meta,
    ) {
        let event = AuditEvent {
            actor_id: Uuid::parse_str(actor_id).ok(),
            action: AUDIT_ACTION_CLOSE.to_owned(),
            entity_type: AUDIT_ENTITY_SUPPORT_REQUEST.to_owned(),
            entity_id: Some(id.to_owned()),
            request_id: (!meta.request_id.is_empty()).then_some(meta.request_id),
            before_state: Some(json!({ "status": before.as_str() })),
            after_state: Some(json!({ "status": SupportRequestStatus::Closed.as_str() })),
            actor_ip: (!meta.ip.is_empty()).then_some(meta.ip),
            user_agent: (!meta.user_agent.is_empty()).then_some(meta.user_agent),
            ..AuditEvent::default()
        };
        let res: Result<(), String> = async {
            let mut tx = self.db.begin().await.map_err(|e| e.to_string())?;
            self.audit
                .write(&mut tx, event)
                .await
                .map_err(|e| e.to_string())?;
            tx.commit().await.map_err(|e| e.to_string())
        }
        .await;
        if let Err(e) = res {
            tracing::error!(error = %e, "support: could not audit the close");
        }
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{SupportCategory, SupportRequestStatus};
    use oxb_mod_users_port::support::SupportMember;

    use super::{AdminCloseSupportRequestInput, Meta};
    use crate::app::testing::Harness;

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
