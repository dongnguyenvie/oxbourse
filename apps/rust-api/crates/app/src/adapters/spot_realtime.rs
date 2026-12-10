//! `oxb_mod_spot` sends private realtime frames (XAP-20, SPT-29) through the realtime hub
//! (ENG-583).

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_realtime::{Envelope, Hub, Sender};
use oxb_kernel_core::AppError;
use oxb_kernel_platform::Deps;
use oxb_mod_spot::app::Notify;
use uuid::Uuid;

/// The realtime hub as the spot module's [`Notify`].
pub struct SpotNotify {
    hub: Arc<Hub>,
}

impl SpotNotify {
    /// On the process's hub: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            hub: deps.hub.clone(),
        }
    }
}

#[async_trait]
impl Notify for SpotNotify {
    async fn send(
        &self,
        member: Uuid,
        kind: &str,
        data: serde_json::Value,
    ) -> Result<(), AppError> {
        let envelope = Envelope::new(kind, &data).map_err(AppError::internal)?;
        self.hub
            .send_to_user(&member.to_string(), &envelope)
            .await
            .map_err(AppError::internal)
    }
}
