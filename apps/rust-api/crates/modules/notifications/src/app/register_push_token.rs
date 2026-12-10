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
