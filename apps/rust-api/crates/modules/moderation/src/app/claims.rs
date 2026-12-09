//! The moderators' live holds on queue items (MOD-12), shared by the queues and the report
//! resolution.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::{AppError, codes};
use oxb_kernel_db::Conn;

use super::UseCases;

/// A moderator's hold on a queue item (MOD-12).
#[derive(Debug, Clone, PartialEq)]
pub struct Claim {
    pub item_type: String,
    pub item_id: String,
    pub moderator_id: String,
    /// The staff account's email: admin accounts carry no name.
    pub moderator_name: String,
    pub claimed_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
}

/// `CLAIMED`: another moderator holds the item.
pub(super) fn claimed(holder: &str) -> AppError {
    AppError::conflict(codes::CLAIMED, format!("being reviewed by {holder}"))
}

impl UseCases {
    /// Refuses a decision on an item someone else holds a live claim on.
    pub(super) async fn assert_free(
        &self,
        conn: Conn<'_>,
        moderator_id: &str,
        item_type: &str,
        item_ids: &[String],
    ) -> Result<(), AppError> {
        if item_ids.is_empty() {
            return Ok(());
        }
        let rows = self
            .repo
            .live_claims(conn, item_type, item_ids, self.clock.now())
            .await?;
        if let Some(r) = rows.iter().find(|r| r.moderator_id != moderator_id) {
            let names = self
                .consumers
                .staff
                .emails(std::slice::from_ref(&r.moderator_id))
                .await
                .unwrap_or_default();
            return Err(claimed(
                names.get(&r.moderator_id).map_or("", String::as_str),
            ));
        }
        Ok(())
    }

    /// The live claims on items, by item id, with the holder's name.
    pub(super) async fn claims_for(
        &self,
        conn: Conn<'_>,
        item_type: &str,
        item_ids: &[String],
    ) -> Result<HashMap<String, Claim>, AppError> {
        let mut out = HashMap::new();
        if item_ids.is_empty() {
            return Ok(out);
        }
        let rows = self
            .repo
            .live_claims(conn, item_type, item_ids, self.clock.now())
            .await?;
        if rows.is_empty() {
            return Ok(out);
        }
        let holders: Vec<String> = rows.iter().map(|r| r.moderator_id.clone()).collect();
        let names = self.consumers.staff.emails(&holders).await?;
        for r in rows {
            out.insert(
                r.item_id.clone(),
                Claim {
                    item_type: item_type.to_owned(),
                    moderator_name: names.get(&r.moderator_id).cloned().unwrap_or_default(),
                    item_id: r.item_id,
                    moderator_id: r.moderator_id,
                    claimed_at: r.created_at,
                    expires_at: r.expires_at,
                },
            );
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use chrono::Duration;

    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn assert_free_rules() {
        let Some(h) = Harness::with_db() else { return };
        let holder = h.staffer("holder@example.test");
        let other = new_id();
        let item = new_id();
        let now = h.clock.now();
        let conn = h.db.conn();
        h.cases
            .repo
            .take_claim(
                conn,
                "REPORT",
                &item,
                &holder,
                now + Duration::minutes(30),
                now,
            )
            .await
            .unwrap();
        let items = [item.clone()];
        let err = h
            .cases
            .assert_free(h.db.conn(), &other, "REPORT", &items)
            .await
            .unwrap_err();
        assert_eq!(err.code(), "CLAIMED");
        assert_eq!(err.status(), 409);
        assert!(err.message().contains("holder@example.test"));
        // The holder, no items and another item type are free.
        h.cases
            .assert_free(h.db.conn(), &holder, "REPORT", &items)
            .await
            .unwrap();
        h.cases
            .assert_free(h.db.conn(), &other, "REPORT", &[])
            .await
            .unwrap();
        h.cases
            .assert_free(h.db.conn(), &other, "FLAG", &items)
            .await
            .unwrap();
        // A claim that ran out holds nothing.
        h.clock.advance(Duration::minutes(31));
        h.cases
            .assert_free(h.db.conn(), &other, "REPORT", &items)
            .await
            .unwrap();
    }
}
