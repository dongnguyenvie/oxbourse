//! The futures side of the copytrading mirroring engine (CPY-20..CPY-28, ENG-583): it maps the
//! engine's types to the futures module's account reads and order path
//! (`oxb_mod_futures::app::accounts`, `placeFuturesOrder`) and to the ledger's balances and
//! transfers between a copy wallet's funds account and its futures account. It forwards only:
//! the futures tables, the PnL maths and the close loop are the futures module's, the `transfer`
//! posting rule the ledger's, the sweep and payout rules the copytrading module's (ENG-580).

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use oxb_kernel_db::{Conn, Db, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_copytrading::app::{
    CopyOrder, CopyPlaced, FillSource, Funding, MirrorVenue, MoneyQuery, StreamCursor, Tier,
    VenueFill, VenueMarket, WalletMoney,
};
use oxb_mod_copytrading::domain::copy_wallet::funds_account;
use oxb_mod_copytrading::domain::mirror::{MarketRules, Side};
use oxb_mod_futures::app::accounts::{self, FillOrigin, MemberFill, StreamAfter};
use oxb_mod_futures::app::{
    Engine, PlaceFuturesOrderInput, SetFuturesLeverageInput, UseCases as FuturesCases,
};
use oxb_mod_futures::domain::{OrderRequest, OrderType, Side as FuturesSide, TimeInForce};
use oxb_mod_ledger::{Ledger, NewTransfer};
use oxb_mod_ledger_port::{AccountKey, Book, Owner, SubBalance, WalletType};
use oxb_mod_marketdata::MarketdataModule;
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{FuturesAudit, FuturesBook, FuturesDepth, FuturesLedger, FuturesMatching};
use oxb_mod_futures::app::{EngineRisk, LogFeeds};

/// The futures use cases on the shared components, for the copy wallets' orders: the same order
/// path as a member's (CPY-20). It only wires structs; its background tasks are the futures
/// module's own.
fn futures_cases(deps: &Deps) -> Arc<FuturesCases> {
    Arc::new(FuturesCases::new(
        deps.db.clone(),
        deps.clock.clone(),
        Arc::new(FuturesLedger::new(deps)),
        Engine {
            matching: Arc::new(FuturesMatching::new(deps)),
            shards: deps.config.engine.shards.clone(),
            max_inflight: deps.config.engine.max_inflight,
            liq_fee_bps: deps.config.engine.liq_fee_bps,
            place_ttl: deps.config.engine.futures_place_ttl,
        },
        Arc::new(EngineRisk),
        Arc::new(LogFeeds::new(&deps.eventlog)),
        Arc::new(FuturesAudit::new(deps)),
        Arc::new(FuturesBook::new(deps)),
        Arc::new(FuturesDepth::new(MarketdataModule::new(deps).depth())),
        deps.realtime.clone(),
        deps.guards.clone(),
    ))
}

/// The ledger and the futures use cases a copy wallet's money and positions go through (CPY-16):
/// its funds account `copy:<walletId>` and its futures account keyed by the wallet id. Shared by
/// [`CopytradingMirror`], [`super::CopytradingAccounts`], [`super::CopytradingDesk`] and
/// [`super::CopytradingStats`]; it holds handles and maps keys only.
pub(crate) struct CopyBook {
    pub(crate) db: Db,
    ledger: Ledger,
    pub(crate) futures: Arc<FuturesCases>,
}

impl CopyBook {
    /// The ledger and the futures use cases on the shared components: it only wires structs.
    pub(crate) fn new(deps: &Deps) -> Self {
        Self {
            db: deps.db.clone(),
            ledger: Ledger::new(deps.clock.clone()),
            futures: futures_cases(deps),
        }
    }

    /// The real-book futures account of `owner` in `asset_id`.
    pub(crate) fn key(owner: Owner, asset_id: Uuid, sub_balance: SubBalance) -> AccountKey {
        AccountKey {
            owner,
            asset_id,
            book: Book::Real,
            wallet_type: WalletType::Futures,
            sub_balance,
        }
    }

    /// The funds account of a copy wallet, as the copytrading module names it.
    pub(crate) fn funds_owner(wallet: Uuid) -> Owner {
        Owner::System(funds_account(wallet))
    }

    /// The cached balances of `keys`, in order, in one statement (LED-5); 0 for an account not
    /// opened yet. It opens nothing.
    pub(crate) async fn balances_of(
        &self,
        conn: Conn<'_>,
        keys: &[AccountKey],
    ) -> Result<Vec<i128>, AppError> {
        self.ledger.balances_of(conn, keys).await
    }

    /// The `transfer` entries of `moves` between `available` accounts on one transaction
    /// ([`Ledger::transfer_many`]).
    pub(crate) async fn transfer_many(
        &self,
        tx: &mut Tx<'_>,
        moves: &[Move],
    ) -> Result<(), AppError> {
        let transfers: Vec<NewTransfer> = moves
            .iter()
            .map(|m| NewTransfer {
                from: Self::key(m.from.clone(), m.asset, SubBalance::Available),
                to: Self::key(m.to.clone(), m.asset, SubBalance::Available),
                amount: m.amount,
                key: m.key.clone(),
            })
            .collect();
        self.ledger.transfer_many(tx, &transfers).await
    }

    /// One `transfer` of `amount` between the `available` accounts of two owners, keyed `key`.
    pub(crate) async fn transfer(
        &self,
        tx: &mut Tx<'_>,
        from: Owner,
        to: Owner,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError> {
        self.transfer_many(
            tx,
            &[Move {
                from,
                to,
                asset,
                amount,
                key: key.to_owned(),
            }],
        )
        .await
    }
}

/// One `transfer` of [`CopyBook::transfer_many`]: `amount` between the `available` accounts of
/// two owners, keyed `key`.
pub(crate) struct Move {
    pub(crate) from: Owner,
    pub(crate) to: Owner,
    pub(crate) asset: Uuid,
    pub(crate) amount: i128,
    pub(crate) key: String,
}

/// The futures module and the ledger as the copytrading module's [`MirrorVenue`].
pub struct CopytradingMirror {
    book: CopyBook,
}

impl CopytradingMirror {
    /// The venue on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            book: CopyBook::new(deps),
        }
    }

    /// The copy wallets' book, shared with the lead's desk ([`super::CopytradingDesk`]).
    pub(crate) fn book(&self) -> &CopyBook {
        &self.book
    }

    /// The sum of `owner`'s `subs` accounts, in one statement on the pool: no transaction, and
    /// it opens no account, so it never waits on one another transaction is opening.
    async fn ledger_balance(
        &self,
        owner: Owner,
        asset: Uuid,
        subs: &[SubBalance],
    ) -> Result<i128, AppError> {
        let keys: Vec<AccountKey> = subs
            .iter()
            .map(|sub| CopyBook::key(owner.clone(), asset, *sub))
            .collect();
        Ok(self
            .book
            .balances_of(self.book.db.conn(), &keys)
            .await?
            .into_iter()
            .sum())
    }
}

/// A futures fill as the engine's fill.
fn venue_fill(f: MemberFill) -> VenueFill {
    VenueFill {
        source: match f.origin {
            FillOrigin::Stream {
                shard,
                seq,
                event_index,
            } => FillSource::Stream {
                shard,
                seq,
                event_index,
            },
            FillOrigin::Adl { adl_key } => FillSource::Adl { adl_key },
        },
        maker: f.maker,
        symbol: f.symbol,
        side: match f.side {
            FuturesSide::Buy => Side::Buy,
            FuturesSide::Sell => Side::Sell,
        },
        quantity: f.quantity,
        price: f.price,
        at: f.at,
    }
}

#[async_trait]
impl MirrorVenue for CopytradingMirror {
    async fn lead_fills(
        &self,
        account: Uuid,
        cursors: &[StreamCursor],
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        let after: Vec<StreamAfter> = cursors
            .iter()
            .map(|c| StreamAfter {
                shard: c.shard,
                seq: c.last_seq,
                event_index: c.last_event_index,
            })
            .collect();
        Ok(
            accounts::stream_fills(&self.book.futures, account, &after, limit)
                .await?
                .into_iter()
                .map(venue_fill)
                .collect(),
        )
    }

    async fn lead_adl_fills(
        &self,
        account: Uuid,
        after: Option<(DateTime<Utc>, String)>,
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        let after = after.as_ref().map(|(at, key)| (*at, key.as_str()));
        Ok(
            accounts::adl_fills(&self.book.futures, account, after, limit)
                .await?
                .into_iter()
                .map(venue_fill)
                .collect(),
        )
    }

    async fn market(&self, symbol: &str) -> Result<Option<VenueMarket>, AppError> {
        Ok(accounts::find_market(&self.book.futures, symbol)
            .await?
            .map(|m| {
                // the brackets, bracket 1 (the lowest notional, the highest leverage) first
                let tiers: Vec<Tier> = m
                    .brackets
                    .iter()
                    .map(|b| Tier {
                        cap: b.notional_cap,
                        max_leverage: b.max_leverage.max(1),
                    })
                    .collect();
                VenueMarket {
                    rules: MarketRules {
                        tick_size: m.tick_size,
                        step_size: m.step_size,
                        min_notional: m.min_notional,
                        max_leverage: tiers.first().map_or(1, |t| t.max_leverage),
                        taker_fee_bps: m.taker_fee_bps,
                        settle_scale: m.settle_scale,
                    },
                    settle_asset_id: m.settle_asset_id,
                    tiers,
                }
            }))
    }

    async fn leverage(&self, account: Uuid, symbol: &str) -> Result<Option<u32>, AppError> {
        accounts::leverage(&self.book.futures, account, symbol).await
    }

    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.ledger_balance(
            Owner::Member(account),
            asset,
            &[SubBalance::Available, SubBalance::Locked],
        )
        .await
    }

    async fn free(&self, account: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.ledger_balance(Owner::Member(account), asset, &[SubBalance::Available])
            .await
    }

    async fn unrealized(&self, account: Uuid) -> Result<i128, AppError> {
        accounts::unrealized_minor(&self.book.futures, account).await
    }

    async fn money(
        &self,
        tx: &mut Tx<'_>,
        wallets: &[MoneyQuery<'_>],
    ) -> Result<Vec<WalletMoney>, AppError> {
        // per wallet: its funds account, then its futures available and locked
        let keys: Vec<AccountKey> = wallets
            .iter()
            .flat_map(|q| {
                [
                    CopyBook::key(
                        CopyBook::funds_owner(q.wallet),
                        q.asset,
                        SubBalance::Available,
                    ),
                    CopyBook::key(Owner::Member(q.wallet), q.asset, SubBalance::Available),
                    CopyBook::key(Owner::Member(q.wallet), q.asset, SubBalance::Locked),
                ]
            })
            .collect();
        let balances = self.book.balances_of(tx.conn(), &keys).await?;
        let pairs: Vec<(Uuid, String)> = wallets
            .iter()
            .filter_map(|q| q.symbol.map(|s| (q.wallet, s.to_owned())))
            .collect();
        let positions = accounts::position_sizes(tx.conn(), &pairs).await?;
        Ok(wallets
            .iter()
            .zip(balances.as_chunks::<3>().0)
            .map(|(q, [funds, free, locked])| WalletMoney {
                funds: *funds,
                balance: free + locked,
                free: *free,
                position: q
                    .symbol
                    .and_then(|s| positions.get(&(q.wallet, s.to_owned())).copied())
                    .unwrap_or(Decimal::ZERO),
            })
            .collect())
    }

    async fn fund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        let moves: Vec<Move> = moves
            .iter()
            .map(|f| Move {
                from: CopyBook::funds_owner(f.wallet),
                to: Owner::Member(f.wallet),
                asset: f.asset,
                amount: f.amount,
                key: f.key.clone(),
            })
            .collect();
        self.book.transfer_many(tx, &moves).await
    }

    async fn flat(&self, tx: &mut Tx<'_>, wallets: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
        accounts::flat_members(tx.conn(), wallets).await
    }

    async fn unfund(&self, tx: &mut Tx<'_>, moves: &[Funding]) -> Result<(), AppError> {
        let moves: Vec<Move> = moves
            .iter()
            .map(|f| Move {
                from: Owner::Member(f.wallet),
                to: CopyBook::funds_owner(f.wallet),
                asset: f.asset,
                amount: f.amount,
                key: f.key.clone(),
            })
            .collect();
        self.book.transfer_many(tx, &moves).await
    }

    async fn set_leverage(
        &self,
        wallet: Uuid,
        symbol: &str,
        leverage: u32,
        key: &str,
    ) -> Result<(), AppError> {
        if self.leverage(wallet, symbol).await? == Some(leverage) {
            return Ok(());
        }
        self.book
            .futures
            .set_futures_leverage(SetFuturesLeverageInput {
                member_id: wallet,
                symbol: symbol.to_owned(),
                leverage,
                idempotency_key: key.to_owned(),
            })
            .await?;
        Ok(())
    }

    async fn place(&self, order: &CopyOrder) -> Result<CopyPlaced, AppError> {
        let request = OrderRequest {
            side: match order.side {
                Side::Buy => FuturesSide::Buy,
                Side::Sell => FuturesSide::Sell,
            },
            order_type: OrderType::Limit,
            time_in_force: Some(TimeInForce::Ioc),
            price: Some(order.limit_price),
            quantity: Some(order.quantity),
            reduce_only: order.reduce_only,
            stop_price: None,
            working_type: None,
            close_position: false,
            take_profit_price: order.take_profit_price,
            stop_loss_price: order.stop_loss_price,
        };
        let placed = self
            .book
            .futures
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: order.wallet,
                symbol: order.symbol.clone(),
                request,
                client_order_id: None,
                idempotency_key: order.key.clone(),
            })
            .await?;
        Ok(CopyPlaced {
            order_id: placed.order.id,
            answered: placed.answered,
            status: placed.order.status.as_str().to_owned(),
            executed: placed
                .order
                .executed_quantity
                .parse::<Decimal>()
                .map_err(|e| AppError::internal(format!("futures executed quantity: {e}")))?,
        })
    }
}
