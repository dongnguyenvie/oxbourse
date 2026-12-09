//! `oxb_mod_moderation` consumes the member flags of the safety module (ENG-583).

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_db::Conn;
use oxb_kernel_platform::Deps;
use oxb_mod_moderation::Flags;
use oxb_mod_moderation::domain::FlagRow;
use oxb_mod_safety::SafetyProvider;

macro_rules! flag {
    ($f:expr) => {{
        let f = $f;
        FlagRow {
            id: f.id,
            user_id: f.user_id,
            r#type: f.r#type,
            priority: f.priority,
            details: f.details,
            resolution: f.resolution,
            created_at: f.created_at,
            resolved_at: f.resolved_at,
        }
    }};
}

pub struct ModerationSafety {
    safety: SafetyProvider,
}

impl ModerationSafety {
    pub fn new(deps: &Deps) -> Self {
        Self {
            safety: oxb_mod_safety::provider(deps),
        }
    }
}

#[async_trait]
impl Flags for ModerationSafety {
    async fn resolve_flag(
        &self,
        user_id: &str,
        typ: &str,
        resolution: &str,
    ) -> Result<bool, AppError> {
        self.safety.resolve_flag(user_id, typ, resolution).await
    }

    async fn flag_queue(
        &self,
        conn: Conn<'_>,
        typ: &str,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .flag_queue(conn, typ, offset, limit)
            .await?;
        Ok(rows.into_iter().map(|r| flag!(r)).collect())
    }

    async fn flag(&self, conn: Conn<'_>, id: &str) -> Result<Option<FlagRow>, AppError> {
        Ok(self
            .safety
            .moderation()
            .flag_by_id(conn, id)
            .await?
            .map(|r| flag!(r)))
    }

    async fn flags_of(
        &self,
        conn: Conn<'_>,
        user_id: &str,
        limit: i64,
    ) -> Result<Vec<FlagRow>, AppError> {
        let rows = self
            .safety
            .moderation()
            .flags_of(conn, user_id, limit)
            .await?;
        Ok(rows.into_iter().map(|r| flag!(r)).collect())
    }

    async fn resolve_flag_by_id(
        &self,
        conn: Conn<'_>,
        id: &str,
        resolution: &str,
        at: DateTime<Utc>,
    ) -> Result<(), AppError> {
        Ok(self
            .safety
            .moderation()
            .resolve_flag_by_id(conn, id, resolution, at)
            .await?)
    }
}
