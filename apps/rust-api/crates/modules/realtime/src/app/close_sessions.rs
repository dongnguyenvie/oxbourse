//! Closes the sockets of a member whose session ended (ENG-37, D6): sign-out, account deletion,
//! ban and suspension. The closer broadcasts on pub/sub, so every process closes its own sockets;
//! closing twice is harmless (idempotent under at-least-once delivery).

use oxb_infra_events::Delivery;
use oxb_infra_queue::{JobError, JobResult};
use oxb_infra_realtime::close_code::SESSION_ENDED;

use super::UseCases;
use crate::domain::{SESSION_ENDED_REASON, SessionEnded};

impl UseCases {
    /// Closes the sockets of one session of the member, or all of them without a session id.
    pub async fn close_session(&self, e: SessionEnded, _d: Delivery) -> JobResult {
        if e.user_id.is_empty() {
            return Ok(());
        }
        let res = if e.session_id.is_empty() {
            self.closer
                .close_user(&e.user_id, SESSION_ENDED, SESSION_ENDED_REASON)
                .await
        } else {
            self.closer
                .close_session(
                    &e.user_id,
                    &e.session_id,
                    SESSION_ENDED,
                    SESSION_ENDED_REASON,
                )
                .await
        };
        res.map_err(|err| JobError::retry(err.to_string()))
    }

    /// Closes every socket of the member (sign-out everywhere, deletion).
    pub async fn close_member(&self, e: SessionEnded, d: Delivery) -> JobResult {
        self.close_session(
            SessionEnded {
                session_id: String::new(),
                ..e
            },
            d,
        )
        .await
    }
}
