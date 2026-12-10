use crate::domain::errors;
use oxb_kernel_core::AppError;
use serde_json::{Value, json};

use super::cache::SETTINGS_KEY;
use super::{Meta, UseCases};
use crate::domain::{
    AUDIT_ACTION_CONFIG_UPDATE, AUDIT_ENTITY_APP_CONFIG, CONFIG_ROW_ID, Settings, SettingsChanges,
};

fn state(s: &Settings) -> Value {
    json!(s)
}

impl UseCases {
    /// Changes the settings (APP-21..28) and audits it; the public config reads the new value at
    /// once because the cached snapshot is dropped.
    pub async fn update_app_config(
        &self,
        actor_id: &str,
        changes: SettingsChanges,
        meta: Meta,
    ) -> Result<Settings, AppError> {
        if !changes.validate() {
            return Err(errors::invalid_version());
        }
        let before = self.settings().await?;
        let mut tx = self.db.begin().await.map_err(AppError::internal)?;
        let after = match self
            .repo
            .save_config(tx.conn(), &changes, actor_id)
            .await
            .map_err(AppError::internal)
        {
            Ok(row) => row,
            Err(e) => {
                return Err(e);
            }
        };
        self.record(
            &mut tx,
            actor_id,
            AUDIT_ACTION_CONFIG_UPDATE,
            AUDIT_ENTITY_APP_CONFIG,
            CONFIG_ROW_ID,
            Some(state(&before)),
            Some(state(&after)),
            &meta,
        )
        .await?;
        tx.commit().await.map_err(AppError::internal)?;
        if let Err(e) = self.cache.delete(&[SETTINGS_KEY]).await {
            tracing::warn!(error = %e, "appconfig: cache invalidation failed (ENG-80)");
        }
        Ok(after)
    }
}
