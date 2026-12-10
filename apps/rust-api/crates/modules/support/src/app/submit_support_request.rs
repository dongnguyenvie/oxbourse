use crate::domain::errors;
use oxb_kernel_core::enums::{
    DevicePlatform, FileFeatureType, SupportCategory, SupportRequestStatus,
};
use oxb_kernel_core::{AppError, ids, validate};

use super::{Row, UseCases};
use crate::domain::{MESSAGE_MAX, MESSAGE_MIN, Request, email_required, invalid_attachment};

/// What `submitSupportRequest` takes.
#[derive(Debug, Clone, PartialEq)]
pub struct SubmitSupportRequestInput {
    pub category: SupportCategory,
    pub message: String,
    pub email: String,
    pub app_version: String,
    pub platform: Option<DevicePlatform>,
    pub locale: String,
    pub attachment_file_id: String,
}

fn some(v: &str) -> Option<String> {
    (!v.is_empty()).then(|| v.to_owned())
}

impl UseCases {
    /// Saves a request from a signed-in member (`user_id` set) or from the website (email
    /// required), claims the screenshot, and mails the inbox and the requester (APP-15..20b).
    pub async fn submit_support_request(
        &self,
        user_id: Option<&str>,
        input: SubmitSupportRequestInput,
    ) -> Result<Row, AppError> {
        let email = validate::normalize_email(&input.email);
        if user_id.is_none() && email.is_empty() {
            return Err(email_required());
        }
        if !email.is_empty() && !validate::email(&email) {
            return Err(errors::invalid_email());
        }
        let msg = input.message.trim().to_owned();
        let n = msg.chars().count();
        if !(MESSAGE_MIN..=MESSAGE_MAX).contains(&n) {
            return Err(errors::invalid_message());
        }

        let mut r = Request {
            id: ids::new_string(),
            user_id: user_id.map(str::to_owned),
            email: some(&email),
            category: input.category,
            message: msg,
            app_version: some(&input.app_version),
            platform: input.platform.map(|p| p.as_str().to_owned()),
            locale: some(&input.locale),
            attachment_file_id: None,
            status: SupportRequestStatus::Open,
            admin_note: None,
            closed_by_id: None,
            closed_at: None,
            created_at: self.clock.now(),
        };

        let mut attached = false;
        if !input.attachment_file_id.is_empty() {
            // APP-20b: a confirmed screenshot upload of this member, claimed once.
            let Some(uid) = user_id else {
                return Err(invalid_attachment());
            };
            let fid = &input.attachment_file_id;
            match self.files.get(fid, uid).await {
                Ok(f) if f.feature_type == FileFeatureType::SupportScreenshot => {}
                _ => return Err(invalid_attachment()),
            }
            if !self.files.attach(fid, uid).await? {
                return Err(invalid_attachment());
            }
            attached = true;
            r.attachment_file_id = Some(fid.clone());
        }
        if let Err(e) = self.repo.create(self.db.conn(), &r).await {
            if attached
                && let Some(fid) = &r.attachment_file_id
                && let Err(e) = self.files.release(fid).await
            {
                tracing::warn!(error = %e, file_id = %fid, "support: attachment release failed (ENG-80)");
            }
            return Err(e.into());
        }

        let member = self.member_of(&r).await;
        let to = if email.is_empty() {
            member
                .as_ref()
                .and_then(|m| m.email.clone())
                .unwrap_or_default()
        } else {
            email
        };
        self.mail_request_received(&r, &to).await;
        Ok(self.row_of(r, member).await)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use oxb_kernel_core::codes;
    use oxb_kernel_core::enums::{FileFeatureType, SupportCategory};
    use oxb_mod_users_port::support::SupportMember;

    use super::SubmitSupportRequestInput;
    use crate::app::testing::Harness;

    fn input(email: &str, message: &str) -> SubmitSupportRequestInput {
        SubmitSupportRequestInput {
            category: SupportCategory::Bug,
            message: message.into(),
            email: email.into(),
            app_version: String::new(),
            platform: None,
            locale: "vi".into(),
            attachment_file_id: String::new(),
        }
    }

    fn code(e: oxb_kernel_core::AppError) -> (u16, &'static str) {
        (e.status(), e.code())
    }

    #[tokio::test]
    async fn submit_support_request_rules() {
        let h = Harness::new();
        let c = &h.cases;
        let ok = "the app crashes on start";

        // signed out: an email is required and must be one
        assert_eq!(
            code(
                c.submit_support_request(None, input("", ok))
                    .await
                    .unwrap_err()
            ),
            (400, codes::EMAIL_REQUIRED)
        );
        assert_eq!(
            code(
                c.submit_support_request(None, input("nope", ok))
                    .await
                    .unwrap_err()
            ),
            (400, codes::INVALID_EMAIL)
        );
        // message 10..2000 characters after trimming
        assert_eq!(
            c.submit_support_request(None, input("a@b.dev", "  short  "))
                .await
                .unwrap_err()
                .code(),
            codes::VALIDATION_FAILED
        );
        let long = "x".repeat(2001);
        assert!(
            c.submit_support_request(None, input("a@b.dev", &long))
                .await
                .is_err()
        );
        let edge = "é".repeat(2000);
        assert!(
            c.submit_support_request(None, input("a@b.dev", &edge))
                .await
                .is_ok()
        );
        assert!(
            h.repo.rows.lock().unwrap().len() == 1,
            "refusals store nothing"
        );

        // an anonymous request: email normalised, inbox + acknowledgement queued
        h.queue.jobs.lock().unwrap().clear();
        let row = c
            .submit_support_request(
                None,
                input("  Ann@Test.DEV ", "  the app crashes on start "),
            )
            .await
            .unwrap();
        assert_eq!(row.request.email.as_deref(), Some("ann@test.dev"));
        assert_eq!(row.request.message, "the app crashes on start");
        assert_eq!(row.request.locale.as_deref(), Some("vi"));
        let mails = h.jobs("support.mail");
        assert_eq!(mails.len(), 2);
        assert_eq!(mails[0]["to"], "inbox@test.dev");
        assert_eq!(mails[0]["data"]["audience"], "inbox");
        assert_eq!(mails[1]["to"], "ann@test.dev");
        assert_eq!(mails[1]["data"]["audience"], "member");
        assert_eq!(mails[1]["data"]["locale"], "vi");

        // a signed-in member needs no email; the acknowledgement goes to the account address
        let uid = oxb_kernel_core::ids::new_string();
        h.members.0.lock().unwrap().insert(
            uid.clone(),
            SupportMember {
                email: Some("member@test.dev".into()),
                first_name: Some("Mem".into()),
            },
        );
        h.queue.jobs.lock().unwrap().clear();
        let row = c
            .submit_support_request(Some(&uid), input("", ok))
            .await
            .unwrap();
        assert_eq!(row.request.user_id.as_deref(), Some(uid.as_str()));
        assert_eq!(row.member.unwrap().first_name.as_deref(), Some("Mem"));
        assert_eq!(h.jobs("support.mail")[1]["to"], "member@test.dev");
    }

    #[tokio::test]
    async fn submit_attachment_and_insert_failure() {
        let h = Harness::new();
        let c = &h.cases;
        let uid = oxb_kernel_core::ids::new_string();
        let ok = "the app crashes on start";
        let with = |f: &str| SubmitSupportRequestInput {
            attachment_file_id: f.into(),
            ..input("", ok)
        };
        let shot = h.files.add(FileFeatureType::SupportScreenshot);
        let wrong = h.files.add(FileFeatureType::ProfilePhoto);

        // a screenshot is for signed-in members only, of the right feature, unknown ids refused
        assert_eq!(
            code(
                c.submit_support_request(
                    None,
                    SubmitSupportRequestInput {
                        email: "a@b.dev".into(),
                        ..with(&shot)
                    }
                )
                .await
                .unwrap_err()
            ),
            (400, codes::INVALID_ATTACHMENT)
        );
        assert_eq!(
            code(
                c.submit_support_request(Some(&uid), with(&wrong))
                    .await
                    .unwrap_err()
            ),
            (400, codes::INVALID_ATTACHMENT)
        );
        assert_eq!(
            code(
                c.submit_support_request(Some(&uid), with("missing"))
                    .await
                    .unwrap_err()
            ),
            (400, codes::INVALID_ATTACHMENT)
        );
        // a screenshot already claimed (attach lost) is refused
        h.files.attach_ok.store(false, Ordering::SeqCst);
        assert_eq!(
            code(
                c.submit_support_request(Some(&uid), with(&shot))
                    .await
                    .unwrap_err()
            ),
            (400, codes::INVALID_ATTACHMENT)
        );
        assert!(h.repo.rows.lock().unwrap().is_empty());

        // the claim and the row go together; the row carries the file and a read URL
        h.files.attach_ok.store(true, Ordering::SeqCst);
        let row = c
            .submit_support_request(Some(&uid), with(&shot))
            .await
            .unwrap();
        assert_eq!(
            row.request.attachment_file_id.as_deref(),
            Some(shot.as_str())
        );
        assert_eq!(
            row.attachment_url,
            Some(format!("https://files.test/{shot}"))
        );
        assert_eq!(*h.files.attached.lock().unwrap(), vec![shot.clone()]);

        // an insert that fails releases the claimed screenshot
        h.repo.fail_create.store(true, Ordering::SeqCst);
        assert!(
            c.submit_support_request(Some(&uid), with(&shot))
                .await
                .is_err()
        );
        assert_eq!(*h.files.released.lock().unwrap(), vec![shot]);
    }
}
