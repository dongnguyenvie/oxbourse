//! `oxb_mod_spot` reads the asset registry and records its staff actions through the assets and
//! admin modules (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;

use oxb_kernel_core::AppError;
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{AuditProvider, AuditRecorder};
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_futures::app::UseCases as FuturesCases;
use oxb_mod_spot::app::{AssetRef, Assets, Audit, MmControl, MmSettings, StaffAction};
use uuid::Uuid;

/// The admin `AuditProvider` as spot's [`Audit`].
pub struct SpotAudit {
    audit: Arc<dyn AuditProvider>,
}

impl SpotAudit {
    pub fn new(deps: &Deps) -> Self {
        Self {
            audit: Arc::new(AuditRecorder::new(deps.audit.clone(), deps.clock.clone())),
        }
    }
}

#[async_trait]
impl Audit for SpotAudit {
    async fn record(&self, tx: &mut Tx<'_>, action: StaffAction) -> Result<(), AppError> {
        self.audit.record(tx, action).await
    }
}

/// The asset registry reader as spot's [`Assets`].
pub struct SpotAssets {
    reader: Arc<AssetsReader>,
}

impl SpotAssets {
    /// A reader over the shared components; it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            reader: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

#[async_trait]
impl Assets for SpotAssets {
    async fn asset(&self, id: Uuid) -> Result<Option<AssetRef>, AppError> {
        let id = id.to_string();
        Ok(self
            .reader
            .list()
            .await?
            .into_iter()
            .find(|a| a.id == id)
            .and_then(|a| {
                Some(AssetRef {
                    id: a.id.parse().ok()?,
                    code: a.code,
                    scale: a.scale,
                    enabled: a.enabled,
                })
            }))
    }
}

/// The kill switch of the market-maker bot as spot's [`MmControl`] (PAP-12, XAD-22): the file
/// `MM_KILL_FILE`, which the bot cancels everything for while it exists.
pub struct SpotMmControl {
    enabled: bool,
    member_id: Option<Uuid>,
    symbols: Vec<String>,
    kill_file: std::path::PathBuf,
    /// Where the bot's perp positions are read (PAP-12).
    perps: Option<Arc<FuturesCases>>,
}

impl SpotMmControl {
    /// Reads the typed `MM_*` settings (ENG-591) with the real `APP_ENV`; it only reads, so the
    /// offline build works. A setting that does not parse reads as a bot that is off, and says so.
    pub fn new(config: &oxb_kernel_config::Config) -> Self {
        let cfg = match super::mm_config(config) {
            Ok(c) => Some(c),
            Err(e) => {
                tracing::warn!(error = %e, "mm-bot settings refused: the kill switch reads as off");
                None
            }
        };
        Self {
            enabled: cfg.as_ref().is_some_and(|c| c.enabled),
            member_id: cfg.as_ref().map(|c| c.member_id).filter(|m| !m.is_nil()),
            symbols: cfg.as_ref().map(|c| c.symbols.clone()).unwrap_or_default(),
            kill_file: cfg.map_or_else(
                || std::path::PathBuf::from(oxb_mod_paper::mm_bot::DEFAULT_KILL_FILE),
                |c| c.kill_file,
            ),
            perps: None,
        }
    }

    /// With the futures use cases, so the bot's status shows its perp positions too.
    #[must_use]
    pub fn with_perps(mut self, cases: Arc<FuturesCases>) -> Self {
        self.perps = Some(cases);
        self
    }
}

#[async_trait]
impl MmControl for SpotMmControl {
    fn settings(&self) -> MmSettings {
        MmSettings {
            enabled: self.enabled,
            killed: self.kill_file.exists(),
            member_id: self.member_id,
            symbols: self.symbols.clone(),
        }
    }

    async fn set_killed(&self, killed: bool) -> Result<(), AppError> {
        let res = if killed {
            tokio::fs::write(&self.kill_file, b"stopped from the admin console\n").await
        } else {
            match tokio::fs::remove_file(&self.kill_file).await {
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
                other => other,
            }
        };
        res.map_err(AppError::internal)
    }

    async fn perp_inventory(&self, member: Uuid) -> Result<Vec<(String, String)>, AppError> {
        let Some(perps) = &self.perps else {
            return Ok(Vec::new());
        };
        Ok(perps
            .list_futures_positions(member, None)
            .await?
            .into_iter()
            .map(|p| {
                let sign = if p.direction == "short" { "-" } else { "" };
                (p.symbol, format!("{sign}{}", p.quantity))
            })
            .collect())
    }
}
