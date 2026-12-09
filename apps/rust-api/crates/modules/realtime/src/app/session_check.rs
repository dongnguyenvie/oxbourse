//! The per-ping session check of the hub: the member guard on the socket's token.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_realtime::SessionCheck;
use oxb_kernel_http::Guards;

/// Runs the member guard on a bearer token: `false` (revoked, banned, expired) closes the socket
/// with 4001.
pub struct GuardsCheck(pub Arc<Guards>);

#[async_trait]
impl SessionCheck for GuardsCheck {
    async fn still_valid(&self, token: &str) -> bool {
        self.0
            .member(Some(&format!("Bearer {token}")))
            .await
            .is_ok()
    }
}
