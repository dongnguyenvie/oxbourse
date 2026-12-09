//! The shared tail of a staff write: audit row, `assets.changed` and commit in one transaction,
//! then the local cache drop (WAL-4, XAD-12).

use oxb_kernel_core::{AppError, FieldError};
use oxb_kernel_db::{DbError, Tx, map_constraint};
use oxb_mod_assets_port::Changed;
use serde_json::Value;

use super::{Meta, UseCases};
use crate::domain::{Asset, Invalid};

/// A 422 for the refused fields.
pub(super) fn refused(invalid: Vec<Invalid>) -> AppError {
    AppError::validation(invalid.into_iter().map(|(l, m)| FieldError::new(l, m)))
}

fn field(location: &'static str, message: &'static str) -> AppError {
    refused(vec![(location, message)])
}

/// A constraint violation of the registry as the 422 it means.
pub(super) fn from_db(err: DbError) -> AppError {
    map_constraint(
        err,
        &[
            ("assets_code_key", || field("body.code", "already exists")),
            ("asset_networks_asset_chain_key", || {
                field("body.chainId", "the asset is already on this chain")
            }),
            ("asset_networks_chain_contract_key", || {
                field("body.contractAddress", "already registered on this chain")
            }),
            ("asset_networks_amounts", || {
                field(
                    "body.maxWithdraw",
                    "expected at least minWithdraw, and no negative amount",
                )
            }),
        ],
    )
}

/// What a write records.
pub(super) struct Done<'a> {
    pub action: &'a str,
    pub entity_type: &'a str,
    pub entity_id: &'a str,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

impl UseCases {
    /// The asset with its networks, or 404.
    pub(super) async fn fetch(&self, id: &str) -> Result<Asset, AppError> {
        self.repo
            .find_asset(self.db.conn(), id)
            .await
            .map_err(AppError::internal)?
            .ok_or_else(|| AppError::not_found("asset not found"))
    }

    /// Audits, publishes `assets.changed` and commits `tx`; on any failure it rolls back.
    pub(super) async fn finish(
        &self,
        mut tx: Tx<'_>,
        actor_id: &str,
        meta: &Meta,
        done: Done<'_>,
    ) -> Result<(), AppError> {
        let r = async {
            self.record(
                &mut tx,
                actor_id,
                done.action,
                done.entity_type,
                done.entity_id,
                done.before,
                done.after,
                meta,
            )
            .await?;
            self.publish_changed(
                &mut tx,
                &Changed {
                    id: done.entity_id.to_owned(),
                },
            )
            .await
        }
        .await;
        match r {
            Ok(()) => tx.commit().await.map_err(AppError::internal)?,
            Err(e) => {
                let _ = tx.rollback().await;
                return Err(e);
            }
        }
        self.invalidate_registry().await;
        Ok(())
    }
}
