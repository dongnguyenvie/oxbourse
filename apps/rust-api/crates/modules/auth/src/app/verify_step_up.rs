//! `verifyStepUp` (SEC-9): a step-up code gives the member's session a proof that lives 5 minutes;
//! [`StepUpGate`] is the check `Guards::require_step_up` runs for the guarded operations.

use std::sync::Arc;
use std::time::Duration;

use chrono::{DateTime, TimeDelta, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_http::{MemberPrincipal, StepUpChecker, ValidateFuture};

use super::UseCases;
use super::otp::OtpKind;
use crate::domain::otp_expired;

/// A step-up proof lives this long (SEC-9).
pub(crate) const STEP_UP_TTL: Duration = Duration::from_secs(5 * 60);

fn proof_key(session_id: &str) -> String {
    format!("stepup:{session_id}")
}

/// 403 `STEP_UP_REQUIRED` (SEC-9).
pub fn step_up_required() -> AppError {
    AppError::forbidden(codes::STEP_UP_REQUIRED, "confirm with an email code first")
}

impl UseCases {
    /// Checks a step-up code (SEC-9) and burns it; the code must be of the step-up kind and have
    /// been mailed to this member's address. The proof is bound to the calling session and lives
    /// 5 minutes; returns when it ends.
    pub async fn verify_step_up(
        &self,
        member: &MemberPrincipal,
        challenge_id: &str,
        code: &str,
    ) -> Result<DateTime<Utc>, AppError> {
        let subject = self.verify_otp(OtpKind::StepUp, challenge_id, code).await?;
        let email = self
            .members
            .find(self.db.conn(), &member.user_id)
            .await?
            .map(|m| m.email);
        if email.as_deref() != Some(subject.as_str()) {
            return Err(otp_expired());
        }
        self.cache
            .set(
                &proof_key(&member.session_id),
                member.user_id.as_bytes(),
                STEP_UP_TTL,
            )
            .await
            .map_err(AppError::internal)?;
        Ok(self.clock.now() + TimeDelta::from_std(STEP_UP_TTL).map_err(AppError::internal)?)
    }

    /// `Ok(())` when the session holds a live step-up proof of its own member (SEC-9).
    pub async fn require_step_up(&self, member: &MemberPrincipal) -> Result<(), AppError> {
        let held = self
            .cache
            .get(&proof_key(&member.session_id))
            .await
            .map_err(AppError::internal)?;
        match held {
            Some(v) if v == member.user_id.as_bytes() => Ok(()),
            _ => Err(step_up_required()),
        }
    }
}

/// The step-up check the auth module binds into the shared guards (SEC-9).
pub struct StepUpGate(Arc<UseCases>);

impl StepUpGate {
    /// The gate over the module's use cases.
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self(cases)
    }
}

impl StepUpChecker for StepUpGate {
    fn require_step_up<'a>(&'a self, member: &'a MemberPrincipal) -> ValidateFuture<'a, ()> {
        Box::pin(self.0.require_step_up(member))
    }
}

#[cfg(test)]
mod tests {
    use oxb_infra_cache::Cache;
    use oxb_kernel_core::enums::Locale;
    use oxb_kernel_http::MemberPrincipal;

    use super::{STEP_UP_TTL, proof_key};
    use crate::app::testing::{Harness, member};

    fn principal(user: &str, session: &str) -> MemberPrincipal {
        MemberPrincipal {
            user_id: user.into(),
            session_id: session.into(),
            status: "ACTIVE".into(),
        }
    }

    #[tokio::test]
    async fn step_up_rules() {
        let h = Harness::new();
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u1", "a@x.io", "ACTIVE"));
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u2", "b@x.io", "ACTIVE"));
        let c = &h.cases;
        let me = principal("u1", "s1");
        // SEC-9: no proof yet
        assert_eq!(
            c.require_step_up(&me).await.unwrap_err().code(),
            "STEP_UP_REQUIRED"
        );
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        // a step-up code never signs in nor confirms a contact change
        assert_eq!(
            c.verify_email_code(&ch.challenge_id, &code)
                .await
                .unwrap_err()
                .code(),
            "OTP_EXPIRED"
        );
        // another member cannot use my code, and it is burnt
        let other = principal("u2", "s2");
        assert!(
            c.verify_step_up(&other, &ch.challenge_id, &code)
                .await
                .is_err()
        );
        assert!(c.require_step_up(&other).await.is_err());
        assert!(
            c.verify_step_up(&me, &ch.challenge_id, &code)
                .await
                .is_err()
        );
        h.clear_cooldown("stepup:a@x.io").await;
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        c.verify_step_up(&me, &ch.challenge_id, &code)
            .await
            .unwrap();
        c.require_step_up(&me).await.unwrap();
        // the proof is bound to the session
        assert_eq!(
            c.require_step_up(&principal("u1", "s9"))
                .await
                .unwrap_err()
                .code(),
            "STEP_UP_REQUIRED"
        );
        // and ends with its 5 minutes
        h.cache.delete(&[proof_key("s1").as_str()]).await.unwrap();
        assert!(c.require_step_up(&me).await.is_err());
    }

    #[tokio::test]
    async fn a_step_up_proof_lives_five_minutes() {
        // SEC-9 (OXB-14.31): the proof ends 5 minutes after the code, never later.
        assert_eq!(STEP_UP_TTL.as_secs(), 300);
        let h = Harness::new();
        h.members
            .rows
            .lock()
            .unwrap()
            .push(member("u1", "a@x.io", "ACTIVE"));
        let c = &h.cases;
        let me = principal("u1", "s1");
        let ch = c.request_step_up_otp("u1", Locale::En).await.unwrap();
        let code = h.mailed_code("a@x.io");
        let ends = c
            .verify_step_up(&me, &ch.challenge_id, &code)
            .await
            .unwrap();
        assert_eq!(
            ends - *h.clock.0.lock().unwrap(),
            chrono::TimeDelta::minutes(5)
        );
        c.require_step_up(&me).await.unwrap();
    }
}
