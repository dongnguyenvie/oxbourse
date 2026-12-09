//! The provider the support module reads members through (APP-20). It answers in the DTOs of
//! `oxb_mod_users_port`; the RB-5 support phase adapts it to the trait support declares.

use std::collections::HashMap;
use std::sync::Arc;

use oxb_kernel_core::AppError;
use oxb_mod_users_port::support::SupportMember;

use super::UseCases;

/// Gives the support module the account email and first name of its requesters.
pub struct SupportReadsProvider {
    cases: Arc<UseCases>,
}

impl SupportReadsProvider {
    /// The provider on the use cases.
    pub fn new(cases: Arc<UseCases>) -> Self {
        Self { cases }
    }

    /// The account email and first name of the users among `ids`, keyed by id. One query.
    pub async fn members(
        &self,
        ids: &[String],
    ) -> Result<HashMap<String, SupportMember>, AppError> {
        let rows = self
            .cases
            .repo
            .find_users(self.cases.db.conn(), ids)
            .await?;
        Ok(rows
            .into_iter()
            .map(|u| {
                let email = (!u.email.is_empty()).then_some(u.email);
                (
                    u.id,
                    SupportMember {
                        email,
                        first_name: u.first_name,
                    },
                )
            })
            .collect())
    }
}
