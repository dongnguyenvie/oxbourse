//! The run of `notifications.receipts` (NTF-10): disables the tokens Expo reports as dead.

use std::collections::HashMap;

use oxb_infra_push::ERROR_DEVICE_NOT_REGISTERED;
use oxb_infra_queue::{JobError, JobResult};

use super::{UseCases, retry};
use crate::domain::jobs::ReceiptsPayload;

impl UseCases {
    pub async fn run_receipts(&self, r: ReceiptsPayload) -> JobResult {
        let ids: Vec<String> = r.tickets.iter().map(|t| t.id.clone()).collect();
        let token_of: HashMap<&str, &str> = r
            .tickets
            .iter()
            .map(|t| (t.id.as_str(), t.token.as_str()))
            .collect();
        let receipts = self
            .push
            .receipts(&ids)
            .await
            .map_err(|e| JobError::retry(e.to_string()))?;
        let mut dead = Vec::new();
        for (id, rc) in receipts {
            if rc.ok {
                continue;
            }
            if rc.error == ERROR_DEVICE_NOT_REGISTERED {
                dead.push(
                    token_of
                        .get(id.as_str())
                        .copied()
                        .unwrap_or_default()
                        .to_owned(),
                );
            } else {
                tracing::warn!(error = %rc.error, message = %rc.message, "expo push receipt error");
            }
        }
        if dead.is_empty() {
            return Ok(());
        }
        self.repo
            .disable_tokens(self.db.conn(), &dead, self.clock.now())
            .await
            .map_err(retry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Repository;
    use crate::app::testing::{Harness, expo, tw};
    use crate::domain::jobs::TicketRef;
    use crate::infra::PgStore;
    use oxb_kernel_core::ids;
    use std::sync::atomic::Ordering;

    #[tokio::test]
    async fn run_receipts_job() {
        let Some(h) = Harness::with_db() else { return };
        let user = ids::new_string();
        let (gone, kept) = (expo(), expo());
        for t in [&gone, &kept] {
            PgStore
                .upsert_token(h.db.conn(), &tw(&user, &ids::new_string(), t, h.now()))
                .await
                .unwrap();
        }
        let payload = ReceiptsPayload {
            tickets: vec![
                TicketRef {
                    id: "t-gone".into(),
                    token: gone.clone(),
                },
                TicketRef {
                    id: "t-kept".into(),
                    token: kept.clone(),
                },
            ],
        };

        // a failed fetch is retried and disables nothing
        h.push.fail_receipts.store(true, Ordering::SeqCst);
        assert!(h.cases.run_receipts(payload.clone()).await.is_err());
        assert_eq!(
            PgStore
                .active_tokens(h.db.conn(), &user)
                .await
                .unwrap()
                .len(),
            2
        );
        h.push.fail_receipts.store(false, Ordering::SeqCst);

        // all receipts ok: nothing changes
        h.cases.run_receipts(payload.clone()).await.unwrap();
        assert_eq!(
            PgStore
                .active_tokens(h.db.conn(), &user)
                .await
                .unwrap()
                .len(),
            2
        );

        // DeviceNotRegistered disables the token of that ticket only
        h.push.bad_receipts.lock().unwrap().insert("t-gone".into());
        h.cases.run_receipts(payload).await.unwrap();
        let active: Vec<_> = PgStore
            .active_tokens(h.db.conn(), &user)
            .await
            .unwrap()
            .into_iter()
            .map(|t| t.token)
            .collect();
        assert_eq!(active, vec![kept]);
        assert_eq!(h.push.receipt_calls.load(Ordering::SeqCst), 3);
    }
}
