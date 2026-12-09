//! `submitBanAppeal` (MOD-82): files an appeal with the token of a refused sign-in, without a
//! session. 5 per IP per hour.

use chrono::{DateTime, Utc};
use oxb_infra_ratelimit::Rule;
use oxb_kernel_core::{AppError, codes, ids};

use super::UseCases;
use super::appeal_tokens::{redeem_token, still_applies, unappealable};
use crate::domain::{
    APPEAL_MESSAGE_MAX, APPEAL_MESSAGE_MIN, APPEAL_RATE_MAX, APPEAL_RATE_WINDOW, Action, Appeal,
};

/// The member's receipt.
#[derive(Debug, Clone, PartialEq)]
pub struct SubmittedAppeal {
    pub id: String,
    pub status: String,
    pub sanction_type: String,
    pub created_at: DateTime<Utc>,
}

impl UseCases {
    /// Files the appeal; `ip` is the client address (empty when unknown).
    pub async fn submit_ban_appeal(
        &self,
        ip: &str,
        token: &str,
        message: &str,
        locale: Option<&str>,
    ) -> Result<SubmittedAppeal, AppError> {
        let rule = Rule {
            limit: APPEAL_RATE_MAX,
            window: APPEAL_RATE_WINDOW,
        };
        let res = self
            .limiter
            .allow(&format!("appeal:{ip}"), rule)
            .await
            .map_err(AppError::internal)?;
        if !res.allowed {
            return Err(AppError::rate_limited_for(res.retry_after));
        }
        let message = message.trim();
        let n = message.chars().count();
        if !(APPEAL_MESSAGE_MIN..=APPEAL_MESSAGE_MAX).contains(&n) {
            return Err(AppError::bad_request(
                codes::MESSAGE_LENGTH,
                "the message must be 20 to 2000 characters",
            ));
        }
        let action = self.eligible(token.trim()).await?;
        let now = self.clock.now();
        let a = Appeal {
            id: ids::new_string(),
            user_id: action.user_id.clone(),
            action_id: action.id.clone(),
            sanction_type: action.r#type.clone(),
            message: message.to_owned(),
            locale: if locale == Some("vi") { "vi" } else { "en" }.to_owned(),
            status: "PENDING".to_owned(),
            note: None,
            decided_by_id: None,
            decided_at: None,
            ip: (!ip.is_empty()).then(|| ip.to_owned()),
            created_at: now,
            updated_at: now,
        };
        if !self.repo.create_appeal(self.db.conn(), &a).await? {
            return Err(AppError::conflict(codes::ALREADY_APPEALED, ""));
        }
        tracing::info!(appeal_id = %a.id, user_id = %a.user_id, action_id = %a.action_id, "moderation: appeal submitted");
        Ok(SubmittedAppeal {
            id: a.id,
            status: a.status,
            sanction_type: action.r#type,
            created_at: a.created_at,
        })
    }

    /// Burns the token and returns its sanction while it can still be appealed.
    async fn eligible(&self, token: &str) -> Result<Action, AppError> {
        let invalid = || AppError::bad_request(codes::APPEAL_TOKEN_INVALID, "");
        let claim = redeem_token(self.cache.as_ref(), token)
            .await?
            .ok_or_else(invalid)?;
        let action = self
            .repo
            .action_by_id(self.db.conn(), &claim.action_id)
            .await?
            .filter(|a| a.user_id == claim.user_id)
            .ok_or_else(invalid)?;
        if self
            .repo
            .appeal_by_action(self.db.conn(), &action.id)
            .await?
            .is_some()
        {
            return Err(AppError::conflict(codes::ALREADY_APPEALED, ""));
        }
        let states = self
            .consumers
            .accounts
            .states(std::slice::from_ref(&action.user_id))
            .await?;
        let applies = still_applies(
            states.get(&action.user_id),
            self.clock.now(),
            &action.r#type,
        );
        if !applies || unappealable(&action) {
            return Err(AppError::bad_request(codes::NOT_ELIGIBLE, ""));
        }
        Ok(action)
    }
}

#[cfg(test)]
mod tests {
    use oxb_kernel_core::enums::ModerationActionType as T;

    use crate::app::testing::{Harness, new_id};
    use crate::app::{ActInput, Meta};

    const OK: &str = "I did nothing wrong, please look again";

    #[tokio::test]
    async fn submit_ban_appeal_rules() {
        let Some(h) = Harness::with_db() else { return };
        let user = h.user();
        let ban = h.act(&user, T::Ban, None).await;
        let ip = new_id();

        // The message is 20..=2000 characters, trimmed; the token survives a bad message.
        let token = h.token_for(&ban).await;
        for bad in [
            "x".repeat(19),
            format!("  {}  ", "y".repeat(19)),
            "z".repeat(2001),
        ] {
            let e = h
                .cases
                .submit_ban_appeal(&ip, &token, &bad, None)
                .await
                .unwrap_err();
            assert_eq!(
                (e.status(), e.code()),
                (400, "MESSAGE_LENGTH"),
                "{}",
                bad.len()
            );
        }
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), "unknown", OK, None)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "APPEAL_TOKEN_INVALID"));

        let got = h
            .cases
            .submit_ban_appeal(&new_id(), &token, &"w".repeat(2000), Some("vi"))
            .await
            .unwrap();
        assert_eq!(
            (got.status.as_str(), got.sanction_type.as_str()),
            ("PENDING", "BAN")
        );
        // The token is single use; a fresh token for the same sanction meets ALREADY_APPEALED.
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &token, OK, None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "APPEAL_TOKEN_INVALID");
        let again = h.token_for(&ban).await;
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &again, OK, None)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (409, "ALREADY_APPEALED"));
        let staff = h.staffer("staff@example.test");
        let queue = h
            .cases
            .admin_decide_ban_appeal(
                &staff,
                &got.id,
                false,
                "a long enough note",
                &Meta::default(),
            )
            .await
            .unwrap();
        assert_eq!(
            (queue.locale.as_str(), queue.user_id.as_str()),
            ("vi", user.as_str())
        );
        assert_eq!(queue.message.len(), 2000);

        // A token of someone else's action is no token.
        let other = h.user();
        let theirs = h.act(&other, T::Ban, None).await;
        let forged = crate::app::appeal_tokens::issue_token(
            &*h.cache,
            &crate::app::appeal_tokens::Claim {
                user_id: user.clone(),
                action_id: theirs.id.clone(),
            },
        )
        .await
        .unwrap();
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &forged, OK, None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "APPEAL_TOKEN_INVALID");

        // NOT_ELIGIBLE: the suspension ran out, the member was restored, the ban is underage.
        let s = h.user();
        let sus = h.act(&s, T::Suspend, Some(2)).await;
        let t = h.token_for(&sus).await;
        h.clock.advance(chrono::Duration::days(3));
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &t, OK, None)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (400, "NOT_ELIGIBLE"));
        let r = h.user();
        let banned = h.act(&r, T::Ban, None).await;
        h.act(&r, T::Restore, None).await;
        let t = h.token_for(&banned).await;
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &t, OK, None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "NOT_ELIGIBLE");
        let minor = h.user();
        let under = h
            .cases
            .act(
                ActInput {
                    user_id: minor.clone(),
                    kind: T::Ban,
                    reason: "underage".into(),
                    note: "a long enough note".into(),
                    days: None,
                    actor_id: None,
                    report_id: None,
                },
                &Meta::default(),
            )
            .await
            .unwrap();
        let t = h.token_for(&under).await;
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), &t, OK, None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "NOT_ELIGIBLE");

        // 5 per IP per hour, bad messages included; another address is not affected.
        let ip = new_id();
        for _ in 0..5 {
            let e = h
                .cases
                .submit_ban_appeal(&ip, "t", "short", None)
                .await
                .unwrap_err();
            assert_eq!(e.code(), "MESSAGE_LENGTH");
        }
        let e = h
            .cases
            .submit_ban_appeal(&ip, "t", OK, None)
            .await
            .unwrap_err();
        assert_eq!((e.status(), e.code()), (429, "RATE_LIMITED"));
        let e = h
            .cases
            .submit_ban_appeal(&new_id(), "t", "short", None)
            .await
            .unwrap_err();
        assert_eq!(e.code(), "MESSAGE_LENGTH");
    }
}
