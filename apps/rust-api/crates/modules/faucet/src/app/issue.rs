//! The issuance both grant paths share (FCT-10, FCT-11, FCT-20): one transaction that serialises
//! the owner's grants, replays a key, checks the caps, posts the `faucet` entry and stores the
//! grant row that mirrors it.

use oxb_infra_audit::AuditEvent;
use oxb_kernel_core::enums::FaucetGrantSource;
use oxb_kernel_core::{AppError, ids};
use oxb_kernel_money::Amount;
use uuid::Uuid;

use super::{GrantPosting, UseCases};
use crate::domain::{Asset, Caps, Grant, check_caps, day_start, idempotency_conflict};

/// A grant and whether it is the first result of a repeated key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issued {
    pub grant: Grant,
    pub replayed: bool,
}

/// One grant to issue.
pub(super) struct IssueRequest {
    pub member: Uuid,
    pub asset: Asset,
    pub caps: Caps,
    pub amount: Amount,
    pub source: FaucetGrantSource,
    /// The staff member of a `STAFF` grant.
    pub granted_by: Option<Uuid>,
    pub key: String,
}

impl IssueRequest {
    /// Whose keys and lock the grant uses: the member for `MEMBER`, the staff member for `STAFF`.
    fn owner(&self) -> Uuid {
        self.granted_by.unwrap_or(self.member)
    }

    fn scope(&self) -> &'static str {
        match self.source {
            FaucetGrantSource::Member => "member",
            FaucetGrantSource::Staff => "staff",
        }
    }
}

impl UseCases {
    /// The grant of a key already used by `owner`, or `IDEMPOTENCY_CONFLICT` when it asked for
    /// another member, asset or amount.
    pub(super) async fn replay(
        &self,
        source: FaucetGrantSource,
        owner: Uuid,
        key: &str,
        member: Uuid,
        asset_code: &str,
        amount: Amount,
    ) -> Result<Option<Issued>, AppError> {
        match self
            .repo
            .find_grant(self.db.conn(), source, owner, key)
            .await?
        {
            Some(g) if g.same_request(member, asset_code, amount) => Ok(Some(Issued {
                grant: g,
                replayed: true,
            })),
            Some(_) => Err(idempotency_conflict()),
            None => Ok(None),
        }
    }

    /// Issues one grant (module doc); `audit` builds the staff audit row from the stored grant.
    pub(super) async fn issue(
        &self,
        req: IssueRequest,
        audit: Option<&(dyn Fn(&Grant) -> AuditEvent + Send + Sync)>,
    ) -> Result<Issued, AppError> {
        let now = self.clock.now();
        let mut tx = self.db.begin().await?;
        self.repo
            .lock_owner(tx.conn(), req.scope(), req.owner())
            .await?;
        // A concurrent request with the same key committed while this one waited for the lock.
        if let Some(g) = self
            .repo
            .find_grant(tx.conn(), req.source, req.owner(), &req.key)
            .await?
        {
            tx.rollback().await?;
            return if g.same_request(req.member, &req.asset.code, req.amount) {
                Ok(Issued {
                    grant: g,
                    replayed: true,
                })
            } else {
                Err(idempotency_conflict())
            };
        }
        let used = match req.source {
            FaucetGrantSource::Member => Some(
                self.repo
                    .member_issued_since(tx.conn(), req.member, req.asset.id, day_start(now))
                    .await?,
            ),
            FaucetGrantSource::Staff => None,
        };
        check_caps(req.caps, req.amount, used)?;
        let id = ids::new();
        let entry_id = self
            .funds
            .post_grant(
                &mut tx,
                &GrantPosting {
                    grant_id: id,
                    member_id: req.member,
                    asset_id: req.asset.id,
                    amount: req.amount,
                },
            )
            .await?;
        let grant = Grant {
            id,
            user_id: req.member,
            asset_id: req.asset.id,
            asset_code: req.asset.code.clone(),
            amount: req.amount,
            source: req.source,
            granted_by: req.granted_by,
            idempotency_key: req.key,
            entry_id,
            created_at: now,
        };
        self.repo.insert_grant(tx.conn(), &grant).await?;
        if let Some(build) = audit {
            self.audit
                .write(&mut tx, build(&grant))
                .await
                .map_err(AppError::internal)?;
        }
        tx.commit().await?;
        Ok(Issued {
            grant,
            replayed: false,
        })
    }
}
