use crate::domain::errors;
use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::SupportRequestStatus;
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
            return Err(errors::note_too_long());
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
            .await?;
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

    /// Writes the audit event; a failed write is logged, never fails the close, but a row always
    /// names its actor (ENG-608): a staff id that is not a uuid fails.
    async fn audit_close(
        &self,
        actor_id: &str,
        id: &str,
        before: &SupportRequestStatus,
        meta: Meta,
    ) -> Result<(), AppError> {
        let actor = Uuid::parse_str(actor_id)
            .map_err(|e| AppError::internal(format!("staff id is not a uuid: {e}")))?;
        let event = AuditEvent {
            actor_id: Some(actor),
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
        Ok(())
    }
}
