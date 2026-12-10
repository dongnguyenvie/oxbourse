//! The futures side of the copytrading mirroring engine (CPY-20..CPY-28, ENG-583): the lead
//! portfolio's fills from `futures_trades` (projected from `evt.perp.<shard>` in stream order,
//! FUT-13), the symbols, the futures accounts of lead portfolios and copy wallets, the ledger moves
//! between a copy wallet's funds account `copy:<walletId>` and its futures account, and the normal
//! futures order path (`placeFuturesOrder`) for the mirrored orders.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use std::collections::HashMap;

use oxb_kernel_db::{Conn, Db, DbError, Tx};
use oxb_kernel_platform::Deps;
use oxb_mod_copytrading::app::{
    CopyOrder, CopyPlaced, FillSource, Funding, MirrorVenue, MoneyQuery, Sweep, Tier, VenueFill,
    VenueMarket, WalletMoney,
};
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
        self.ledger
            .post(tx, &transfer_entry(from, to, amount, key))
            .await?;
        Ok(())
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

    /// The `transfer` entries of `moves` on one transaction (LED-20, LED-21): their accounts are
    /// found in one statement and the entries posted at once ([`Ledger::post_many`]).
    pub(crate) async fn transfer_many(
        &self,
        tx: &mut Tx<'_>,
        moves: &[Move],
    ) -> Result<(), AppError> {
        let keys: Vec<AccountKey> = moves
            .iter()
            .flat_map(|m| {
                [
                    Self::key(m.from.clone(), m.asset, SubBalance::Available),
                    Self::key(m.to.clone(), m.asset, SubBalance::Available),
                ]
            })
            .collect();
        let accounts = self.ledger.accounts_of(tx, &keys).await?;
        let entries: Vec<NewEntry> = moves
            .iter()
            .zip(accounts.as_chunks::<2>().0)
            .map(|(m, [from, to])| transfer_entry(*from, *to, m.amount, &m.key))
            .collect();
        self.ledger.post_many(tx, &entries).await?;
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
    /// The engine's housekeeping calls it again while a position is left (CPY-28): a close is
    /// keyed `copy-close:<account>:<symbol>:<size>:<attempt>`, the attempt the number of the
    /// account's ended close orders on the symbol, so a close cancelled on a thin book is sent
    /// again under a new key, while one still live is left to work (a lost answer meets its
    /// own key, XAP-2).
    pub(crate) async fn close_all(&self, account: Uuid) -> Result<(), AppError> {
        if let Err(e) = self
            .futures
            .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
                member_id: account,
                symbol: None,
            })
            .await
        {
            tracing::warn!(account = %account, error = %e, "copy wallet: cancel failed");
        }
        // each position with its close orders: ended ones and live ones
        let positions: Vec<(String, i64, String, i64, i64)> = {
            let mut guard = self.db.conn().acquire().await?;
            sqlx::query_as(
                "SELECT p.symbol, p.size_lots, (abs(p.size_lots)::numeric * m.step_size)::text, \
                 count(o.id) FILTER (WHERE o.status NOT IN ('pending', 'new', \
                 'partially_filled')), \
                 count(o.id) FILTER (WHERE o.status IN ('pending', 'new', 'partially_filled')) \
                 FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
                 LEFT JOIN futures_orders o ON o.member_id = p.member_id \
                 AND o.symbol = p.symbol AND o.idempotency_key LIKE 'copy-close:%' \
                 WHERE p.member_id = $1 AND p.size_lots <> 0 \
                 GROUP BY p.symbol, p.size_lots, m.step_size ORDER BY p.symbol",
            )
            .bind(account)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?
        };
        for (symbol, size, quantity, ended, live) in positions {
            if live > 0 {
                continue;
            }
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
                    idempotency_key: format!("copy-close:{account}:{symbol}:{size}:{ended}"),
                })
                .await;
            if let Err(e) = placed {
                tracing::warn!(account = %account, symbol, error = %e, "copy wallet: close failed");
            }
        }
        Ok(())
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

/// One `transfer` entry of `amount` from account `from` to account `to`, keyed `key` (LED-20).
fn transfer_entry(from: Uuid, to: Uuid, amount: i128, key: &str) -> NewEntry {
    let amount = Amount::from_minor(amount);
    NewEntry {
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

#[derive(sqlx::FromRow)]
struct AdlRow {
    adl_key: String,
    maker: bool,
    symbol: String,
    side: String,
    quantity: String,
    price: String,
    created_at: chrono::DateTime<chrono::Utc>,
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
            // a fill of the account with itself moves nothing and is left out; an ADL row has no
            // engine event and is read by `lead_adl_fills` (CPY-26)
            sqlx::query_as(
                "WITH c (shard, seq, idx) AS (SELECT * FROM unnest($2::int[], $3::bigint[], \
                 $4::int[])) \
                 SELECT t.shard, t.seq, t.event_index, (t.maker_member_id = $1) AS maker, \
                 t.symbol, CASE WHEN t.taker_member_id = $1 THEN t.taker_side \
                 WHEN t.taker_side = 'buy' THEN 'sell' ELSE 'buy' END AS side, \
                 t.quantity::text AS quantity, t.price::text AS price, t.created_at \
                 FROM futures_trades t LEFT JOIN c ON c.shard = t.shard \
                 WHERE (t.maker_member_id = $1 OR t.taker_member_id = $1) \
                 AND t.maker_member_id <> t.taker_member_id AND t.adl_key IS NULL \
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
                    source: FillSource::Stream {
                        shard: r.shard,
                        seq: r.seq,
                        event_index: r.event_index,
                    },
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

    async fn lead_adl_fills(&self, account: Uuid, limit: i64) -> Result<Vec<VenueFill>, AppError> {
        let rows: Vec<AdlRow> = {
            let mut guard = self.book.db.conn().acquire().await?;
            // the ADL rows of the account (RSK-52) not yet applied to its portfolio's lead
            // position (`copy_mirror_adl_fills`, CPY-26), oldest first
            sqlx::query_as(
                "SELECT t.adl_key, (t.maker_member_id = $1) AS maker, t.symbol, \
                 CASE WHEN t.taker_member_id = $1 THEN t.taker_side \
                 WHEN t.taker_side = 'buy' THEN 'sell' ELSE 'buy' END AS side, \
                 t.quantity::text AS quantity, t.price::text AS price, t.created_at \
                 FROM futures_trades t \
                 WHERE (t.maker_member_id = $1 OR t.taker_member_id = $1) \
                 AND t.maker_member_id <> t.taker_member_id AND t.adl_key IS NOT NULL \
                 AND NOT EXISTS (SELECT 1 FROM copy_mirror_adl_fills a \
                 WHERE a.portfolio_id = $1 AND a.adl_key = t.adl_key) \
                 ORDER BY t.created_at, t.id LIMIT $2",
            )
            .bind(account)
            .bind(limit)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?
        };
        rows.into_iter()
            .map(|r| {
                Ok(VenueFill {
                    source: FillSource::Adl { adl_key: r.adl_key },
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
        let (row, brackets): (Option<MarketRow>, Vec<(Option<String>, i32)>) = {
            let mut guard = self.book.db.conn().acquire().await?;
            let row = sqlx::query_as(
                "SELECT tick_size::text AS tick_size, step_size::text AS step_size, \
                 min_notional::text AS min_notional, taker_fee_bps, settle_scale, \
                 settle_asset_id FROM futures_markets WHERE symbol = $1",
            )
            .bind(symbol)
            .fetch_optional(&mut *guard)
            .await
            .map_err(db_err)?;
            // the brackets, bracket 1 (the lowest notional, the highest leverage) first (RSK-50)
            let brackets = sqlx::query_as(
                "SELECT notional_cap::text, max_leverage FROM futures_market_brackets \
                 WHERE symbol = $1 ORDER BY bracket",
            )
            .bind(symbol)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?;
            (row, brackets)
        };
        let tiers = brackets
            .into_iter()
            .map(|(cap, max_leverage)| {
                Ok(Tier {
                    cap: cap
                        .map(|c| c.parse::<i128>().map_err(AppError::internal))
                        .transpose()?,
                    max_leverage: u32::try_from(max_leverage).unwrap_or(1).max(1),
                })
            })
            .collect::<Result<Vec<Tier>, AppError>>()?;
        let max_leverage = tiers.first().map_or(1, |t| t.max_leverage);
        row.map(|r| {
            Ok(VenueMarket {
                rules: MarketRules {
                    tick_size: dec(&r.tick_size)?,
                    step_size: dec(&r.step_size)?,
                    min_notional: dec(&r.min_notional)?,
                    max_leverage,
                    taker_fee_bps: u32::try_from(r.taker_fee_bps).unwrap_or(0),
                    settle_scale: u32::try_from(r.settle_scale).unwrap_or(0),
                },
                settle_asset_id: r.settle_asset_id,
                tiers,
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
        let (ids, symbols): (Vec<Uuid>, Vec<String>) = wallets
            .iter()
            .filter_map(|q| q.symbol.map(|s| (q.wallet, s.to_owned())))
            .unzip();
        let positions: HashMap<(Uuid, String), Decimal> = if ids.is_empty() {
            HashMap::new()
        } else {
            let mut guard = tx.conn().acquire().await?;
            let rows: Vec<(Uuid, String, String)> = sqlx::query_as(
                "SELECT p.member_id, p.symbol, (p.size_lots::numeric * m.step_size)::text \
                 FROM futures_positions p JOIN futures_markets m ON m.symbol = p.symbol \
                 WHERE (p.member_id, p.symbol) IN \
                 (SELECT * FROM unnest($1::uuid[], $2::text[]))",
            )
            .bind(&ids)
            .bind(&symbols)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?;
            rows.into_iter()
                .map(|(w, s, size)| Ok(((w, s), dec(&size)?)))
                .collect::<Result<_, AppError>>()?
        };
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

    async fn sweep(&self, sweeps: &[Sweep]) -> Result<(), AppError> {
        if sweeps.is_empty() {
            return Ok(());
        }
        let mut tx = self.book.db.begin().await?;
        let wallets: Vec<Uuid> = sweeps.iter().map(|s| s.wallet).collect();
        // the wallets that hold no position and no live order
        let flat: Vec<Uuid> = {
            let mut guard = tx.conn().acquire().await?;
            sqlx::query_scalar(
                "SELECT w FROM unnest($1::uuid[]) AS t(w) \
                 WHERE NOT EXISTS (SELECT 1 FROM futures_positions p WHERE p.member_id = w \
                 AND p.size_lots <> 0) AND NOT EXISTS (SELECT 1 FROM futures_orders o \
                 WHERE o.member_id = w AND o.status IN ('pending', 'new', 'partially_filled'))",
            )
            .bind(&wallets)
            .fetch_all(&mut *guard)
            .await
            .map_err(db_err)?
        };
        let flat: Vec<&Sweep> = sweeps.iter().filter(|s| flat.contains(&s.wallet)).collect();
        let keys: Vec<AccountKey> = flat
            .iter()
            .map(|s| CopyBook::key(Owner::Member(s.wallet), s.asset, SubBalance::Available))
            .collect();
        let free = self.book.balances_of(tx.conn(), &keys).await?;
        let moves: Vec<Move> = flat
            .iter()
            .zip(free)
            .filter(|(_, free)| *free > 0)
            .map(|(s, free)| Move {
                from: Owner::Member(s.wallet),
                to: CopyBook::funds_owner(s.wallet),
                asset: s.asset,
                amount: free,
                key: format!("{}:{free}", s.key),
            })
            .collect();
        self.book.transfer_many(&mut tx, &moves).await?;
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
