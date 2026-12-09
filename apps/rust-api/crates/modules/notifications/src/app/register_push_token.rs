//! `registerPushToken` (NTF-9): stores this device's Expo token, moving it away from another member
//! or device.

use oxb_kernel_core::{AppError, ids};

use super::UseCases;
use super::ports::TokenWrite;
use crate::domain::{errors, is_expo_token, normalize_locale};

/// The token and its device.
#[derive(Debug, Clone)]
pub struct RegisterPushTokenInput {
    pub token: String,
    pub device_id: String,
    pub platform: &'static str,
}

impl UseCases {
    pub async fn register_push_token(
        &self,
        user_id: &str,
        input: RegisterPushTokenInput,
    ) -> Result<(), AppError> {
        if !is_expo_token(&input.token) {
            return Err(errors::invalid_push_token());
        }
        let locale = self
            .consumers
            .accounts
            .locale(user_id)
            .await?
            .map_or("en", |l| normalize_locale(&l));
        let w = TokenWrite {
            id: ids::new_string(),
            user_id: user_id.to_owned(),
            device_id: input.device_id,
            token: input.token,
            platform: input.platform.to_owned(),
            locale: locale.to_owned(),
            now: self.clock.now(),
        };
        let mut tx = self.db.begin().await?;
        self.repo
            .free_token(tx.conn(), &w.token, &w.user_id, &w.device_id)
            .await?;
        self.repo.upsert_token(tx.conn(), &w).await?;
        tx.commit().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Repository;
    use crate::app::testing::{Harness, account, expo};
    use crate::infra::PgStore;
    use chrono::Duration;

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
