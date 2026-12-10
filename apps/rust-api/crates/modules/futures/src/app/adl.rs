//! Auto-deleveraging in the use cases (RSK-52): the risk service decides an ADL and records it
//! with the marks it used (RSK-54); [`UseCases::apply_adl`] applies the decision once, against the
//! positions as they are then, in one transaction with its ledger entries. The bankrupt position
//! closes at its bankruptcy price against the ranked opposite positions, each closing at the same
//! price: no fee, no book. [`UseCases::insurance_balance`] is the fund the decision weighs.

use std::collections::BTreeMap;

use oxb_kernel_core::AppError;
use uuid::Uuid;

use super::gateway::{position_of, risk_spec};
use super::projector::insurance_shortfall;
use super::risk_loop::{excess_on, pair};
use super::streams::{Outbox, TradeUpdate};
use super::triggers::expire_armed_tp_sl;
use super::{EntryKind, FundsAccount, FundsEntry, FuturesPosition, UseCases};
use crate::domain::{
    AdlApplied, AdlExecution, AdlLeg, FEES_ACCOUNT, LiqAccount, LiquidationFill, MarginType,
    PositionSide, PositionState, Side, WalletCover, fund_shortfall, insurance_account, pnl_account,
    settle_fill, wallet_cover,
};
use crate::infra;

impl UseCases {
    /// The insurance fund of `symbol`'s settle asset now (RSK-21); it may be below zero (RSK-26).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database or ledger error.
    pub async fn insurance_balance(&self, symbol: &str) -> Result<i128, AppError> {
        let market = self.market(symbol).await?;
        // a read: the transaction only carries the ledger read, and is rolled back
        let mut tx = self.db.begin().await?;
        let balance = self
            .funds
            .system_balance(
                &mut tx,
                &insurance_account(&market.settle_code),
                market.settle_asset_id,
            )
            .await?;
        tx.rollback().await?;
        Ok(balance)
    }

    /// Applies ADL decision `adl` once (RSK-52): in one transaction, the positions involved are
    /// locked in (member, side) order; each reduction in queue order still open on the opposite
    /// side of the bankrupt position closes min(its planned lots, its size, what is left of the
    /// bankrupt size) at the bankruptcy price (a `trade` entry keyed `<id>:<member>:<side>`, its
    /// realized `PnL` against `pnl:<SYMBOL>`, no fee), then the bankrupt position closes what they
    /// took at the same price (a `liquidation` entry settled as a fill of no fee and no
    /// liquidation fee, RSK-25, RSK-51); the decision is recorded applied. `None` when it was
    /// applied before; else the lots closed (zero when the bankrupt position closed or turned
    /// since) and the fund's shortfall, which alerts staff (RSK-22).
    ///
    /// # Errors
    /// `UNKNOWN_SYMBOL`, a database or ledger error; nothing is applied then.
    pub async fn apply_adl(&self, adl: &AdlExecution) -> Result<Option<AdlApplied>, AppError> {
        let market = self.market(&adl.symbol).await?;
        let spec = risk_spec(&market)?;
        let now = self.clock.now();
        let as_i64 = |v: u64| i64::try_from(v).map_err(AppError::internal);
        let mut tx = self.db.begin().await?;
        let recorded = (
            as_i64(adl.ticks)?,
            as_i64(adl.bankrupt.lots)?,
            i32::try_from(adl.reductions.len()).map_err(AppError::internal)?,
        );
        if !infra::mark_adl_applied(&mut tx, &adl.id, &adl.symbol, recorded, now).await? {
            tx.rollback().await?;
            return Ok(None);
        }
        let leverage = i32::try_from(market.default_leverage()).map_err(AppError::internal)?;
        let mut keys: Vec<(Uuid, PositionSide)> = std::iter::once(&adl.bankrupt)
            .chain(&adl.reductions)
            .map(|l| (l.member, l.side))
            .collect();
        // the lock order of FUT-21: by (member, side), before any order row
        keys.sort();
        keys.dedup();
        let mut positions = BTreeMap::new();
        for (member, side) in keys {
            let row = super::hedge::lock_side(&mut tx, member, &market, side, leverage).await?;
            positions.insert((member, side), position_of(&row)?);
        }
        // then their orders on the symbol by id, before any entry (FUT-21)
        let members: Vec<Uuid> = positions
            .keys()
            .map(|&(member, _)| member)
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        infra::lock_orders(&mut tx, &[], (&members, &market.symbol)).await?;
        let bankrupt_key = (adl.bankrupt.member, adl.bankrupt.side);
        let bankrupt = positions
            .get(&bankrupt_key)
            .copied()
            .ok_or_else(|| AppError::internal("futures adl: bankrupt position not locked"))?;
        // the side of the bankrupt position, and the side its close trades
        let held = if adl.long { Side::Buy } else { Side::Sell };
        let mut applied = AdlApplied::default();
        if bankrupt.side() != Some(held) {
            infra::set_adl_lots(&mut tx, &adl.id, 0).await?;
            tx.commit().await?;
            return Ok(Some(applied));
        }
        let fund_name = insurance_account(&market.settle_code);
        let mut fund_balance = self
            .funds
            .system_balance(&mut tx, &fund_name, market.settle_asset_id)
            .await?;
        let mut left = adl.bankrupt.lots.min(bankrupt.lots());
        let mut outbox = Outbox::default();
        let mut cancels = Vec::new();
        // each reduction's fill: its key, lots and realized PnL (FUT-14)
        let mut fills: Vec<(&AdlLeg, u64, i128)> = Vec::new();
        for r in &adl.reductions {
            if left == 0 {
                break;
            }
            let key = (r.member, r.side);
            if key == bankrupt_key {
                continue;
            }
            let Some(before) = positions.get(&key).copied() else {
                continue;
            };
            // the opposite side of the bankrupt position; its close trades the bankrupt's side
            if before.side() != Some(held.opposite()) {
                continue;
            }
            let take = r.lots.min(before.lots()).min(left);
            if take == 0 {
                continue;
            }
            let effect = self.risk.fill(&spec, &before, held, adl.ticks, take)?;
            let mut settled = settle_fill(&before, &effect, 0, 0, 0);
            let cross = infra::margin_type::is_cross(&mut tx, r.member, &market.symbol).await?;
            let wallet = if cross && settled.loss_cover > 0 {
                let available = self
                    .funds
                    .available(&mut tx, r.member, market.settle_asset_id)
                    .await?;
                wallet_cover(&mut settled, available)
            } else {
                WalletCover::default()
            };
            applied.shortfall += fund_shortfall(fund_balance, settled.loss_cover);
            fund_balance -= settled.loss_cover;
            let available = FundsAccount::Available(r.member);
            let locked = FundsAccount::Locked(r.member);
            let pnl = FundsAccount::System(pnl_account(&market.symbol));
            let fund = FundsAccount::System(fund_name.clone());
            let mut postings = Vec::new();
            pair(
                &mut postings,
                locked.clone(),
                available.clone(),
                settled.release,
            );
            pair(
                &mut postings,
                pnl.clone(),
                available.clone(),
                settled.profit,
            );
            pair(
                &mut postings,
                available.clone(),
                pnl.clone(),
                settled.loss_from_release,
            );
            pair(&mut postings, locked, pnl.clone(), settled.loss_from_margin);
            pair(&mut postings, fund, pnl.clone(), settled.loss_cover);
            pair(&mut postings, available, pnl, wallet.loss);
            if !postings.is_empty() {
                self.funds
                    .post(
                        &mut tx,
                        &FundsEntry {
                            idempotency_key: adl.key(r),
                            kind: EntryKind::Trade,
                            reference: Some(adl.id.clone()),
                            asset_id: market.settle_asset_id,
                            postings,
                        },
                    )
                    .await?;
            }
            let after = PositionState {
                size: effect.size,
                entry_value: effect.entry_value,
                margin: settled.margin_after,
                leverage: before.leverage,
                realized_pnl: before.realized_pnl + effect.realized_pnl,
            };
            self.write_adl_side(&mut tx, &mut outbox, &market, key, &after, cross)
                .await?;
            for id in excess_on(
                &mut tx,
                self.risk.as_ref(),
                &market,
                (&after, r.side),
                r.member,
            )
            .await?
            {
                cancels.push((id, r.member));
            }
            positions.insert(key, after);
            fills.push((r, take, effect.realized_pnl));
            left -= take;
            applied.lots += take;
        }
        if applied.lots > 0 {
            let cross =
                infra::margin_type::is_cross(&mut tx, adl.bankrupt.member, &market.symbol).await?;
            let wallet = if cross {
                Some(
                    self.funds
                        .available(&mut tx, adl.bankrupt.member, market.settle_asset_id)
                        .await?,
                )
            } else {
                None
            };
            let s = self.risk.settle_liquidation(
                &spec,
                &bankrupt,
                &LiquidationFill {
                    ticks: adl.ticks,
                    lots: applied.lots,
                    trading_fee: 0,
                    fee_bps: 0,
                    insurance_balance: fund_balance,
                    wallet,
                },
            )?;
            let member = adl.bankrupt.member;
            let account = |a: LiqAccount| match a {
                LiqAccount::PositionMargin => FundsAccount::Locked(member),
                LiqAccount::Counterparty => FundsAccount::System(pnl_account(&market.symbol)),
                LiqAccount::Fees => FundsAccount::System(FEES_ACCOUNT.to_owned()),
                LiqAccount::Insurance => FundsAccount::System(fund_name.clone()),
                LiqAccount::Wallet => FundsAccount::Available(member),
            };
            let mut postings = Vec::with_capacity(s.moves.len() * 2);
            for m in &s.moves {
                pair(&mut postings, account(m.from), account(m.to), m.amount);
            }
            if !postings.is_empty() {
                self.funds
                    .post(
                        &mut tx,
                        &FundsEntry {
                            idempotency_key: adl.key(&adl.bankrupt),
                            kind: EntryKind::Liquidation,
                            reference: Some(adl.id.clone()),
                            asset_id: market.settle_asset_id,
                            postings,
                        },
                    )
                    .await?;
            }
            applied.shortfall += s.shortfall;
            let after = PositionState {
                size: s.size,
                entry_value: s.entry_value,
                margin: s.margin,
                leverage: bankrupt.leverage,
                realized_pnl: bankrupt.realized_pnl + s.realized_pnl,
            };
            self.write_adl_side(&mut tx, &mut outbox, &market, bankrupt_key, &after, cross)
                .await?;
            self.record_adl_fills(&mut tx, &mut outbox, &market, adl, &fills, s.realized_pnl)
                .await?;
        }
        infra::set_adl_lots(&mut tx, &adl.id, as_i64(applied.lots)?).await?;
        insurance_shortfall(&market.symbol, applied.shortfall);
        tx.commit().await?;
        outbox.send(&self.realtime).await;
        if !cancels.is_empty() {
            let shard = self.shard_of(&market.symbol)?;
            for (order, member) in cancels {
                // a cancel lost here is found again at the member's next position change
                if let Err(e) = self
                    .engine
                    .matching
                    .cancel(shard, &market.symbol, order, member)
                    .await
                {
                    tracing::warn!(order, symbol = %market.symbol, error = %e, "futures adl: reduce-only excess cancel not sent");
                }
            }
        }
        tracing::warn!(id = %adl.id, symbol = %market.symbol, lots = applied.lots,
            ticks = adl.ticks, "futures: auto-deleveraged");
        Ok(Some(applied))
    }

    /// Records each reduction of an applied ADL as a fill (RSK-52, FUT-14): the reduced
    /// position's side and the bankrupt one's at the bankruptcy price, no fee, the bankrupt
    /// position's realized `PnL` shared by the reductions' lots (the rounding on the last), and
    /// queues both members' `trades` frames.
    async fn record_adl_fills(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        outbox: &mut Outbox,
        market: &crate::domain::Market,
        adl: &AdlExecution,
        fills: &[(&AdlLeg, u64, i128)],
        bankrupt_pnl: i128,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        let spec = market
            .spec()
            .map_err(|e| AppError::internal(format!("{}: {e}", market.symbol)))?;
        let total: u64 = fills.iter().map(|f| f.1).sum();
        let mut pnl_left = bankrupt_pnl;
        // the bankrupt long closes by selling, a short by buying
        let bankrupt_trades = if adl.long { Side::Sell } else { Side::Buy };
        for (i, (r, lots, pnl)) in fills.iter().enumerate() {
            let share = if i + 1 == fills.len() {
                pnl_left
            } else {
                bankrupt_pnl * i128::from(*lots) / i128::from(total.max(1))
            };
            pnl_left -= share;
            let quote = spec
                .value(adl.ticks, *lots)
                .ok_or_else(|| AppError::internal("futures adl: notional overflow"))?;
            let quote = market.amount(i128::try_from(quote).map_err(AppError::internal)?);
            let price = market.price(adl.ticks).to_string();
            let quantity = market.quantity(*lots).to_string();
            let Some(trade_id) = infra::insert_adl_trade(
                tx,
                &infra::NewAdlTrade {
                    key: adl.key(r),
                    symbol: &market.symbol,
                    reduced_member: r.member,
                    reduced_side: r.side.as_str(),
                    bankrupt_member: adl.bankrupt.member,
                    bankrupt_side: adl.bankrupt.side.as_str(),
                    bankrupt_trades: bankrupt_trades.as_str(),
                    price: price.clone(),
                    quantity: quantity.clone(),
                    quote_quantity: quote.to_string(),
                    reduced_realized_pnl: pnl.to_string(),
                    bankrupt_realized_pnl: share.to_string(),
                    now,
                },
            )
            .await?
            else {
                continue;
            };
            for (member, side, realized) in [
                (r.member, bankrupt_trades.opposite(), *pnl),
                (adl.bankrupt.member, bankrupt_trades, share),
            ] {
                outbox
                    .trade(
                        tx,
                        member,
                        TradeUpdate {
                            seq: 0,
                            product: "futures",
                            trade_id: trade_id.to_string(),
                            symbol: market.symbol.clone(),
                            order_id: "0".to_owned(),
                            side: side.as_str().to_owned(),
                            is_maker: member == r.member,
                            price: price.clone(),
                            quantity: quantity.clone(),
                            fee: "0".to_owned(),
                            realized_pnl: market.amount(realized).to_string(),
                        },
                    )
                    .await?;
            }
        }
        Ok(())
    }

    /// Writes a position an ADL changed and queues its frame; a position left flat expires its
    /// armed TP/SL of that side (FUT-8, RSK-53).
    async fn write_adl_side(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        outbox: &mut Outbox,
        market: &crate::domain::Market,
        (member, side): (Uuid, PositionSide),
        after: &PositionState,
        cross: bool,
    ) -> Result<(), AppError> {
        let now = self.clock.now();
        super::hedge::write_side(tx, member, market, side, after, now).await?;
        outbox
            .position(
                tx,
                member,
                &FuturesPosition::of(market, after, None, None, now)
                    .on_side(side)
                    .with_margin_type(MarginType::of(cross)),
            )
            .await?;
        if after.size == 0 {
            expire_armed_tp_sl(
                self.funds.as_ref(),
                tx,
                outbox,
                (member, &market.symbol, side),
                now,
            )
            .await?;
        }
        Ok(())
    }
}
