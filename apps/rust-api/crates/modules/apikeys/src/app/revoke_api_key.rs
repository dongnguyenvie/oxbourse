use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::UseCases;
use crate::domain::errors;
use crate::infra;

/// What `revokeApiKey` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevokeApiKey {
    pub id: Uuid,
}

impl UseCases {
    /// Revokes one live key of the member for good; another member's, an unknown or a revoked key
    /// is 404 (XAP-6).
    ///
    /// # Errors
    /// `NOT_FOUND`, a database error.
    pub async fn revoke_api_key(
        &self,
        member_id: Uuid,
        id: Uuid,
    ) -> Result<RevokeApiKey, AppError> {
        if !infra::revoke(self.db.conn(), member_id, id, self.clock.now()).await? {
            return Err(errors::api_key_not_found());
        }
        Ok(RevokeApiKey { id })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: revokeApiKey rules (XAP-6)"]
    fn revoke_api_key_rules() {}
}
