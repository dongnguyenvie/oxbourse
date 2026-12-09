use oxb_infra_queue::{JobError, JobResult};

use super::UseCases;
use crate::domain::jobs::MailPayload;

impl UseCases {
    /// The run of `support.mail`: sends the mail of one job. Delivery is at least once (ENG-485); a
    /// send failure is retried.
    pub async fn run_mail(&self, payload: MailPayload) -> JobResult {
        self.mail
            .send(&payload.template, &payload.to, &payload.data)
            .await
            .map_err(|e| JobError::retry(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use crate::app::testing::Harness;
    use crate::domain::jobs::MailPayload;

    fn payload() -> MailPayload {
        MailPayload {
            template: "support-request-reply".into(),
            to: "who@test.dev".into(),
            data: [
                ("note".to_owned(), serde_json::json!("we fixed it")),
                ("originalMessage".to_owned(), serde_json::json!("it broke")),
                ("locale".to_owned(), serde_json::json!("en")),
            ]
            .into(),
        }
    }

    #[tokio::test]
    async fn mail_job() {
        let h = Harness::new();
        h.cases.run_mail(payload()).await.unwrap();
        let sent = h.mailer.to("who@test.dev");
        assert_eq!(
            sent.len(),
            1,
            "the template of the payload goes to its address"
        );
        assert!(sent[0].html.contains("we fixed it") || sent[0].text.contains("we fixed it"));

        // a send failure is retried by the queue
        h.mailer.fail.store(true, Ordering::SeqCst);
        let e = h.cases.run_mail(payload()).await.unwrap_err();
        assert!(matches!(e, oxb_infra_queue::JobError::Retry(_)), "{e:?}");
        assert_eq!(h.mailer.sent().len(), 1);
    }

    #[tokio::test]
    async fn unknown_template_is_an_error() {
        let h = Harness::new();
        let mut p = payload();
        p.template = "no-such-template".into();
        assert!(h.cases.run_mail(p).await.is_err());
    }
}
