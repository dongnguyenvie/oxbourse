//! The lead's desk on a lead portfolio (CPY-70..CPY-75, ENG-583): the portfolio's futures account
//! is keyed by the portfolio id (CPY-2, CPY-26). Funding is one balanced `transfer` entry between
//! the lead's futures `available` and the account's; orders, cancels, leverage and reads go
//! through the futures use cases, the same path as a member's own (`placeFuturesOrder` and its
//! risk checks), so the account's fills are the lead fills the mirroring engine reads.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{Page, PageInput};
use oxb_kernel_db::Tx;
use oxb_kernel_platform::Deps;
use oxb_mod_assets::{AssetsModule, AssetsReader};
use oxb_mod_copytrading::app::{
    DeskBalance, DeskCanceled, DeskOrder, DeskOrderRequest, DeskPlaced, DeskPosition, LeadDesk,
    MirrorVenue,
};
use oxb_mod_copytrading::domain::mirror::Side;
use oxb_mod_futures::app::{
    CancelAllFuturesOrdersInput, FuturesOrder, FuturesPosition, PlaceFuturesOrderInput,
    SetFuturesLeverageInput,
};
use oxb_mod_futures::domain::{
    OrderRequest, OrderType, Side as FuturesSide, TimeInForce, WorkingType,
};
use oxb_mod_ledger_port::Owner;
use uuid::Uuid;

use super::CopytradingMirror;

/// The futures module and the ledger as the copytrading module's [`LeadDesk`].
pub struct CopytradingDesk {
    venue: CopytradingMirror,
    assets: Arc<AssetsReader>,
}

impl CopytradingDesk {
    /// The desk on the shared components: it only wires structs.
    pub fn new(deps: &Deps) -> Self {
        Self {
            venue: CopytradingMirror::new(deps),
            assets: AssetsModule::new(deps, Arc::new(super::AssetsAdmin::new(deps))).reader(),
        }
    }
}

fn order(o: FuturesOrder) -> DeskOrder {
    DeskOrder {
        id: o.id,
        symbol: o.symbol,
        client_order_id: o.client_order_id,
        side: o.side,
        order_type: o.order_type,
        time_in_force: o.time_in_force,
        price: o.price,
        quantity: o.quantity,
        reduce_only: o.reduce_only,
        leverage: o.leverage,
        executed_quantity: o.executed_quantity,
        cumulative_quote_quantity: o.cumulative_quote_quantity,
        status: o.status.as_str().to_owned(),
        reject_reason: o.reject_reason,
        stop_price: o.stop_price,
        working_type: o.working_type,
        close_position: o.close_position,
        parent_order_id: o.parent_order_id,
        created_at: o.created_at,
        updated_at: o.updated_at,
    }
}

fn position(p: FuturesPosition) -> DeskPosition {
    DeskPosition {
        symbol: p.symbol,
        direction: p.direction.to_owned(),
        quantity: p.quantity,
        entry_price: p.entry_price,
        mark_price: p.mark_price,
        notional: p.notional,
        unrealized_pnl: p.unrealized_pnl,
        margin: p.margin,
        leverage: p.leverage,
        maintenance_margin: p.maintenance_margin,
        margin_ratio: p.margin_ratio,
        liquidation_price: p.liquidation_price,
        realized_pnl: p.realized_pnl,
        updated_at: p.updated_at,
    }
}

fn page(p: Page<FuturesOrder>) -> Page<DeskOrder> {
    Page {
        data: p.data.into_iter().map(order).collect(),
        page_info: p.page_info,
    }
}

fn tif(s: &str) -> Option<TimeInForce> {
    match s {
        "gtc" => Some(TimeInForce::Gtc),
        "ioc" => Some(TimeInForce::Ioc),
        "fok" => Some(TimeInForce::Fok),
        "post_only" => Some(TimeInForce::PostOnly),
        _ => None,
    }
}

fn request(r: &DeskOrderRequest) -> Result<OrderRequest, AppError> {
    let bad = |what: &str| AppError::internal(format!("lead desk: unknown {what}"));
    Ok(OrderRequest {
        side: match r.side {
            Side::Buy => FuturesSide::Buy,
            Side::Sell => FuturesSide::Sell,
        },
        order_type: OrderType::parse(&r.order_type).ok_or_else(|| bad("order type"))?,
        time_in_force: r
            .time_in_force
            .as_deref()
            .map(|t| tif(t).ok_or_else(|| bad("time in force")))
            .transpose()?,
        price: r.price,
        quantity: r.quantity,
        reduce_only: r.reduce_only,
        stop_price: r.stop_price,
        working_type: r
            .working_type
            .as_deref()
            .map(|w| WorkingType::parse(w).ok_or_else(|| bad("working type")))
            .transpose()?,
        close_position: r.close_position,
        take_profit_price: r.take_profit_price,
        stop_loss_price: r.stop_loss_price,
    })
}

#[async_trait]
impl LeadDesk for CopytradingDesk {
    async fn settlement(&self) -> Result<(Uuid, u32), AppError> {
        let assets = self.assets.list().await?;
        let usdt = assets
            .iter()
            .find(|a| a.code == "USDT")
            .ok_or_else(|| AppError::internal("no USDT asset"))?;
        let id = Uuid::parse_str(&usdt.id).map_err(AppError::internal)?;
        Ok((id, u32::try_from(usdt.scale).unwrap_or(0)))
    }

    async fn balance(&self, account: Uuid, asset: Uuid) -> Result<DeskBalance, AppError> {
        let available = self.venue.free(account, asset).await?;
        let total = self.venue.balance(account, asset).await?;
        let unrealized = self.venue.unrealized(account).await?;
        Ok(DeskBalance {
            available,
            locked: total - available,
            unrealized,
        })
    }

    async fn transfer(
        &self,
        tx: &mut Tx<'_>,
        member: Uuid,
        account: Uuid,
        asset: Uuid,
        amount: i64,
        into: bool,
        key: &str,
    ) -> Result<(), AppError> {
        let (from, to) = if into {
            (Owner::Member(member), Owner::Member(account))
        } else {
            (Owner::Member(account), Owner::Member(member))
        };
        self.venue
            .book()
            .transfer(tx, from, to, asset, i128::from(amount), key)
            .await
    }

    async fn place(
        &self,
        account: Uuid,
        r: DeskOrderRequest,
        key: &str,
    ) -> Result<DeskPlaced, AppError> {
        let placed = self
            .venue
            .book()
            .futures
            .place_futures_order(PlaceFuturesOrderInput {
                member_id: account,
                symbol: r.symbol.clone(),
                request: request(&r)?,
                client_order_id: r.client_order_id.clone(),
                idempotency_key: key.to_owned(),
            })
            .await?;
        Ok(DeskPlaced {
            order: order(placed.order),
            answered: placed.answered,
        })
    }

    async fn cancel(&self, account: Uuid, order_id: i64) -> Result<DeskPlaced, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .cancel_futures_order(account, order_id)
            .await?;
        Ok(DeskPlaced {
            order: order(out.order),
            answered: out.answered,
        })
    }

    async fn cancel_all(
        &self,
        account: Uuid,
        symbol: Option<String>,
    ) -> Result<DeskCanceled, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .cancel_all_futures_orders(CancelAllFuturesOrdersInput {
                member_id: account,
                symbol,
            })
            .await?;
        Ok(DeskCanceled {
            canceled_order_ids: out.canceled_order_ids,
            answered: out.answered,
        })
    }

    async fn set_leverage(
        &self,
        account: Uuid,
        symbol: &str,
        leverage: u32,
        key: &str,
    ) -> Result<DeskPosition, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .set_futures_leverage(SetFuturesLeverageInput {
                member_id: account,
                symbol: symbol.to_owned(),
                leverage,
                idempotency_key: key.to_owned(),
            })
            .await?;
        Ok(position(out))
    }

    async fn positions(
        &self,
        account: Uuid,
        symbol: Option<&str>,
    ) -> Result<Vec<DeskPosition>, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .list_futures_positions(account, symbol)
            .await?;
        Ok(out.into_iter().map(position).collect())
    }

    async fn open_orders(
        &self,
        account: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .list_futures_open_orders(account, symbol, input)
            .await?;
        Ok(page(out))
    }

    async fn order_history(
        &self,
        account: Uuid,
        symbol: Option<&str>,
        input: &PageInput,
    ) -> Result<Page<DeskOrder>, AppError> {
        let out = self
            .venue
            .book()
            .futures
            .list_futures_order_history(account, symbol, input)
            .await?;
        Ok(page(out))
    }
}
