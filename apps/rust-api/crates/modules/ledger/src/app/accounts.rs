//! The ledger as the port's [`AccountReader`] (ENG-583).

use chrono::{DateTime, Utc};
use oxb_kernel_db::Db;
use oxb_mod_ledger_port::{AccountFlow, AccountKey, AccountReader, FlowFilter, Read, Uuid};

use crate::infra::accounts_read;

/// Reads accounts and their entries, without opening or writing anything.
pub struct Accounts {
    db: Db,
}

impl Accounts {
    /// Wires the database handle: no query.
    pub fn new(db: Db) -> Self {
        Self { db }
    }
}

impl AccountReader for Accounts {
    fn balance<'a>(&'a self, key: &'a AccountKey) -> Read<'a, i128> {
        Box::pin(async move {
            let Some(account) = accounts_read::account_id(&self.db, key).await? else {
                return Ok(0);
            };
            Ok(accounts_read::balance(&self.db, account).await?)
        })
    }

    fn flows<'a>(
        &'a self,
        key: &'a AccountKey,
        filter: FlowFilter,
        after: Option<(DateTime<Utc>, Uuid)>,
        limit: i64,
    ) -> Read<'a, Vec<AccountFlow>> {
        Box::pin(async move {
            let account = accounts_read::account_id(&self.db, key).await?;
            if account.is_none() && filter == FlowFilter::Account {
                return Ok(Vec::new());
            }
            Ok(accounts_read::flows(&self.db, account, filter, after, limit).await?)
        })
    }

    fn traded_since(&self, member: Uuid, asset_id: Uuid, since: DateTime<Utc>) -> Read<'_, bool> {
        Box::pin(async move {
            Ok(accounts_read::traded_since(&self.db, member, asset_id, since).await?)
        })
    }
}
