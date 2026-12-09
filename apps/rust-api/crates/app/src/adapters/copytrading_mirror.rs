//! The futures side of the copytrading mirroring engine (CPY-20..CPY-28, ENG-583): the lead
//! portfolio's fills from `futures_trades` (projected from `evt.perp.<shard>` in stream order,
//! FUT-13), the symbols, the futures accounts of lead portfolios and copy wallets, the ledger moves
//! between a copy wallet's funds account `copy:<walletId>` and its futures account, and the normal
//! futures order path (`placeFuturesOrder`) for the mirrored orders.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_copytrading::app::{CopyOrder, CopyPlaced, MirrorVenue, VenueFill, VenueMarket};
use oxb_mod_copytrading::domain::mirror::{MarketRules, Side};
use oxb_mod_copytrading::infra::mirrors::CursorRow;
use oxb_mod_futures::app::{
    CancelAllFuturesOrdersInput, Engine, PlaceFuturesOrderInput, SetFuturesLeverageInput,
    UseCases as FuturesCases,
};
use oxb_mod_futures::domain::{OrderRequest, OrderType, Side as FuturesSide, TimeInForce};
use oxb_mod_ledger::Ledger;
use oxb_mod_ledger_port::{
    AccountKey, Amount, Book, EntryKind, NewEntry, NewPosting, Owner, Side as LedgerSide,
    SubBalance, WalletType,
};
use rust_decimal::Decimal;
use uuid::Uuid;

use super::{
    FuturesAudit, FuturesBook, FuturesDepth, FuturesFeeds, FuturesLedger, FuturesMatching,
    FuturesRisk,
};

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
        },
        Arc::new(FuturesRisk),
        Arc::new(FuturesFeeds::new(deps)),
        Arc::new(FuturesAudit::new(deps)),
        Arc::new(FuturesBook::new(deps)),
        Arc::new(FuturesDepth::new(deps)),
        deps.realtime.clone(),
        deps.guards.clone(),
    ))
}

/// A copy wallet's money and positions: its funds account `copy:<walletId>` and its futures
/// account keyed by the wallet id (CPY-16). Shared by [`CopytradingMirror`] and
/// [`super::CopytradingAccounts`].
pub(crate) struct CopyBook {
    pub(crate) db: Db,
    ledger: Ledger,
    pub(crate) futures: Arc<FuturesCases>,
}

fn db_err(e: sqlx::Error) -> AppError {
    DbError::from_sqlx(e).into()
}

fn dec(s: &str) -> Result<Decimal, AppError> {
    s.parse::<Decimal>().map_err(AppError::internal)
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

    fn key(owner: Owner, asset_id: Uuid, sub_balance: SubBalance) -> AccountKey {
        AccountKey {
            owner,
            asset_id,
            book: Book::Real,
            wallet_type: WalletType::Futures,
            sub_balance,
        }
    }

    /// The funds account of a copy wallet.
    pub(crate) fn funds_owner(wallet: Uuid) -> Owner {
        Owner::System(format!("copy:{wallet}"))
    }

    /// The balance of `owner`'s `sub_balance` account, minor units.
    pub(crate) async fn balance(
        &self,
        tx: &mut Tx<'_>,
        owner: Owner,
        asset: Uuid,
        sub_balance: SubBalance,
    ) -> Result<i128, AppError> {
        let account = self
            .ledger
            .account(tx, &Self::key(owner, asset, sub_balance))
            .await?;
        let balances = self.ledger.balances(tx.conn(), &[account]).await?;
        Ok(balances.first().map_or(0, |b| b.balance.minor()))
    }

    /// One `transfer` entry of `amount` between two `available` accounts, keyed `key` (LED-20).
    pub(crate) async fn transfer(
        &self,
        tx: &mut Tx<'_>,
        from: Owner,
        to: Owner,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError> {
        let from = self
            .ledger
            .account(tx, &Self::key(from, asset, SubBalance::Available))
            .await?;
        let to = self
            .ledger
            .account(tx, &Self::key(to, asset, SubBalance::Available))
            .await?;
        let amount = Amount::from_minor(amount);
        self.ledger
            .post(
                tx,
                &NewEntry {
                    idempotency_key: key.to_owned(),
                    kind: EntryKind::Transfer,
                    reference: Some(key.to_owned()),
                    reverses_entry_id: None,
                    postings: vec![
                        NewPosting {
                            account_id: from,
                            side: LedgerSide::Debit,
                            amount,
                        },
                        NewPosting {
                            account_id: to,
                            side: LedgerSide::Credit,
                            amount,
                        },
                    ],
                },
            )
            .await?;
        Ok(())
    }

    /// Moves the free funds of the wallet's futures account back to its funds account, keyed
    /// `<key>:<amount>` so a repeat with another amount is its own entry.
    pub(crate) async fn sweep_free(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
        key: &str,
    ) -> Result<(), AppError> {
        let free = self
            .balance(tx, Owner::Member(wallet), asset, SubBalance::Available)
            .await?;
        if free > 0 {
            self.transfer(
                tx,
                Owner::Member(wallet),
                Self::funds_owner(wallet),
                asset,
                free,
                &format!("{key}:{free}"),
            )
            .await?;
        }
        Ok(())
    }

    /// Positions and live orders of a futures account.
    pub(crate) async fn open_count(conn: Conn<'_>, account: Uuid) -> Result<i64, AppError> {
        let mut guard = conn.acquire().await?;
        sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM futures_positions WHERE member_id = $1 \
             AND size_lots <> 0) + (SELECT count(*) FROM futures_orders WHERE member_id = $1 \
             AND status IN ('pending', 'new', 'partially_filled'))",
        )
        .bind(account)
        .fetch_one(&mut *guard)
        .await
        .map_err(db_err)
    }

    /// Cancels the account's orders and closes each of its positions with a reduce-only market
    /// order (CPY-13, CPY-14). A position that does not close stays open; the error is logged.
    pub(crate) async fn close_all(&self, account: Uuid) -> Result<(), AppError> {
        if let Err(e) = self
            .futures
            .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
                member_id: account,
                symbol: None,
            })
            .await
        {
            tracing::warn!(account = %account, err = %e, "copy wallet: cancel failed");
        }
        let positions: Vec<(String, i64, String)> = {
            let mut guard = self.db.conn().acquire().await?;
            sqlx::query_as(
                "SELECT p.symbol, p.size_lots, (abs(p.size_lots)::numeric * m.step_size)::text \
                 FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
                 WHERE p.member_id = $1 AND p.size_lots <> 0 ORDER BY p.symbol",
            )
            .bind(account)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?
        };
        for (symbol, size, quantity) in positions {
            let request = OrderRequest {
                side: if size > 0 {
                    FuturesSide::Sell
                } else {
                    FuturesSide::Buy
                },
                order_type: OrderType::Market,
                time_in_force: None,
                price: None,
                quantity: Some(dec(&quantity)?),
                reduce_only: true,
                stop_price: None,
                working_type: None,
                close_position: false,
                take_profit_price: None,
                stop_loss_price: None,
            };
            let placed = self
                .futures
                .place_futures_order(PlaceFuturesOrderInput {
                    member_id: account,
                    symbol: symbol.clone(),
                    request,
                    client_order_id: None,
                    idempotency_key: format!("copy-close:{account}:{symbol}:{size}"),
                })
                .await;
            if let Err(e) = placed {
                tracing::warn!(account = %account, symbol, err = %e, "copy wallet: close failed");
            }
        }
        Ok(())
    }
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

    async fn ledger_balance(
        &self,
        owner: Owner,
        asset: Uuid,
        subs: &[SubBalance],
    ) -> Result<i128, AppError> {
        let mut tx = self.book.db.begin().await?;
        let mut total = 0;
        for sub in subs {
            total += self
                .book
                .balance(&mut tx, owner.clone(), asset, *sub)
                .await?;
        }
        tx.commit().await?;
        Ok(total)
    }
}

#[derive(sqlx::FromRow)]
struct FillRow {
    shard: i32,
    seq: i64,
    event_index: i32,
    maker: bool,
    symbol: String,
    side: String,
    quantity: String,
    price: String,
    created_at: chrono::DateTime<chrono::Utc>,
}

#[derive(sqlx::FromRow)]
struct MarketRow {
    tick_size: String,
    step_size: String,
    min_notional: String,
    max_leverage: i32,
    taker_fee_bps: i32,
    settle_scale: i16,
    settle_asset_id: Uuid,
}

#[async_trait]
impl MirrorVenue for CopytradingMirror {
    async fn lead_fills(
        &self,
        account: Uuid,
        cursors: &[CursorRow],
        limit: i64,
    ) -> Result<Vec<VenueFill>, AppError> {
        let shards: Vec<i32> = cursors.iter().map(|c| c.shard).collect();
        let seqs: Vec<i64> = cursors.iter().map(|c| c.last_seq).collect();
        let indexes: Vec<i32> = cursors.iter().map(|c| c.last_event_index).collect();
        let rows: Vec<FillRow> = {
            let mut guard = self.book.db.conn().acquire().await?;
            // a fill of the account with itself moves nothing and is left out
            sqlx::query_as(
                "WITH c (shard, seq, idx) AS (SELECT * FROM unnest($2::int[], $3::bigint[], \
                 $4::int[])) \
                 SELECT t.shard, t.seq, t.event_index, (t.maker_member_id = $1) AS maker, \
                 t.symbol, CASE WHEN t.taker_member_id = $1 THEN t.taker_side \
                 WHEN t.taker_side = 'buy' THEN 'sell' ELSE 'buy' END AS side, \
                 t.quantity::text AS quantity, t.price::text AS price, t.created_at \
                 FROM futures_trades t LEFT JOIN c ON c.shard = t.shard \
                 WHERE (t.maker_member_id = $1 OR t.taker_member_id = $1) \
                 AND t.maker_member_id <> t.taker_member_id \
                 AND (c.shard IS NULL OR (t.seq, t.event_index) > (c.seq, c.idx)) \
                 ORDER BY t.shard, t.seq, t.event_index LIMIT $5",
            )
            .bind(account)
            .bind(&shards)
            .bind(&seqs)
            .bind(&indexes)
            .bind(limit)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?
        };
        rows.into_iter()
            .map(|r| {
                Ok(VenueFill {
                    shard: r.shard,
                    seq: r.seq,
                    event_index: r.event_index,
                    maker: r.maker,
                    symbol: r.symbol,
                    side: Side::parse(&r.side).ok_or_else(|| AppError::internal("fill side"))?,
                    quantity: dec(&r.quantity)?,
                    price: dec(&r.price)?,
                    at: r.created_at,
                })
            })
            .collect()
    }

    async fn market(&self, symbol: &str) -> Result<Option<VenueMarket>, AppError> {
        let row: Option<MarketRow> = {
            let mut guard = self.book.db.conn().acquire().await?;
            sqlx::query_as(
                "SELECT tick_size::text AS tick_size, step_size::text AS step_size, \
                 min_notional::text AS min_notional, max_leverage, taker_fee_bps, settle_scale, \
                 settle_asset_id FROM futures_markets WHERE symbol = $1",
            )
            .bind(symbol)
            .fetch_optional(&mut *guard)
            .await
            .map_err(db_err)?
        };
        row.map(|r| {
            Ok(VenueMarket {
                rules: MarketRules {
                    tick_size: dec(&r.tick_size)?,
                    step_size: dec(&r.step_size)?,
                    min_notional: dec(&r.min_notional)?,
                    max_leverage: u32::try_from(r.max_leverage).unwrap_or(1),
                    taker_fee_bps: u32::try_from(r.taker_fee_bps).unwrap_or(0),
                    settle_scale: u32::try_from(r.settle_scale).unwrap_or(0),
                },
                settle_asset_id: r.settle_asset_id,
            })
        })
        .transpose()
    }

    async fn leverage(&self, account: Uuid, symbol: &str) -> Result<Option<u32>, AppError> {
        let mut guard = self.book.db.conn().acquire().await?;
        let found: Option<i32> = sqlx::query_scalar(
            "SELECT leverage FROM futures_positions WHERE member_id = $1 AND symbol = $2",
        )
        .bind(account)
        .bind(symbol)
        .fetch_optional(&mut *guard)
        .await
        .map_err(db_err)?;
        Ok(found.and_then(|l| u32::try_from(l).ok()))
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
        let positions = self
            .book
            .futures
            .list_futures_positions(account, None)
            .await?;
        let mut total: i128 = 0;
        for p in positions {
            let (Some(pnl), Some(market)) = (p.unrealized_pnl, self.market(&p.symbol).await?)
            else {
                continue;
            };
            let scale = Decimal::from(10_i64.pow(market.rules.settle_scale));
            let minor = dec(&pnl)?
                .checked_mul(scale)
                .and_then(|d| rust_decimal::prelude::ToPrimitive::to_i128(&d.trunc()))
                .unwrap_or(0);
            total += minor;
        }
        Ok(total)
    }

    async fn position(&self, account: Uuid, symbol: &str) -> Result<Decimal, AppError> {
        let mut guard = self.book.db.conn().acquire().await?;
        let found: Option<String> = sqlx::query_scalar(
            "SELECT (p.size_lots::numeric * m.step_size)::text FROM futures_positions p \
             JOIN futures_markets m ON m.symbol = p.symbol \
             WHERE p.member_id = $1 AND p.symbol = $2",
        )
        .bind(account)
        .bind(symbol)
        .fetch_optional(&mut *guard)
        .await
        .map_err(db_err)?;
        found.map_or(Ok(Decimal::ZERO), |s| dec(&s))
    }

    async fn funds(&self, tx: &mut Tx<'_>, wallet: Uuid, asset: Uuid) -> Result<i128, AppError> {
        self.book
            .balance(
                tx,
                CopyBook::funds_owner(wallet),
                asset,
                SubBalance::Available,
            )
            .await
    }

    async fn fund(
        &self,
        tx: &mut Tx<'_>,
        wallet: Uuid,
        asset: Uuid,
        amount: i128,
        key: &str,
    ) -> Result<(), AppError> {
        self.book
            .transfer(
                tx,
                CopyBook::funds_owner(wallet),
                Owner::Member(wallet),
                asset,
                amount,
                &format!("{key}:{amount}"),
            )
            .await
    }

    async fn sweep(&self, wallet: Uuid, asset: Uuid, key: &str) -> Result<(), AppError> {
        let mut tx = self.book.db.begin().await?;
        if CopyBook::open_count(tx.conn(), wallet).await? == 0 {
            self.book.sweep_free(&mut tx, wallet, asset, key).await?;
        }
        tx.commit().await?;
        Ok(())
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
            executed: dec(&placed.order.executed_quantity).unwrap_or(Decimal::ZERO),
        })
    }
}
