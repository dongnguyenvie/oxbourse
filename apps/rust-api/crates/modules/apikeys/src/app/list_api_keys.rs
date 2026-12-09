use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::{ApiKey, UseCases};
use crate::infra;

/// One key of `listApiKeys`.
pub type ListApiKeys = ApiKey;

/// The keyset of a key page (ENG-61).
#[derive(Serialize, Deserialize)]
struct KeyCursor {
    at: DateTime<Utc>,
    id: Uuid,
}

impl UseCases {
    /// The member's live keys, newest first, without secret (XAP-6).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_api_keys(
        &self,
        member_id: Uuid,
        input: &PageInput,
    ) -> Result<Page<ListApiKeys>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<KeyCursor>)
            .transpose()?
            .map(|c| (c.at, c.id));
        let rows = infra::live(
            self.db.conn(),
            member_id,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        let keys: Vec<ListApiKeys> = rows.into_iter().map(ApiKey::from).collect();
        paging::build(keys, input, |k: &ListApiKeys| KeyCursor {
            at: k.created_at,
            id: k.id,
        })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket: unit: listApiKeys rules (XAP-6)"]
    fn list_api_keys_rules() {}
}
