//! The per-ping session check of the hub: the member and consent guards on the socket's token.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_infra_realtime::SessionCheck;
use oxb_kernel_http::Guards;

/// Runs the member and consent guards on a bearer token: `false` (revoked, banned, expired, or a
/// new Terms or Privacy version not yet accepted, ACC-27) closes the socket with 4001.
pub struct GuardsCheck(pub Arc<Guards>);

#[async_trait]
impl SessionCheck for GuardsCheck {
    async fn still_valid(&self, token: &str) -> bool {
        match self.0.member(Some(&format!("Bearer {token}"))).await {
            Ok(member) => self.0.require_consent(&member).await.is_ok(),
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_socket_stays_open_only_with_a_live_session_and_consent() {
        let (cases, _) = crate::testutil::cases();
        let check = GuardsCheck(cases.guards.clone());
        assert!(check.still_valid("good").await);
        assert!(!check.still_valid("stale").await);
        assert!(!check.still_valid("bad").await);
    }
}
