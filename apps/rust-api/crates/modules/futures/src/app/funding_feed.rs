//! Funding of the `risk` service (RSK-30..33): the premium of each symbol sampled each minute from
//! the recorded mark ticks (`evt.mark_<symbol>.0`, RSK-8), the rate at each 8 h funding time and the
//! payments between longs and shorts, recorded once per (symbol, funding time) on the event log and
//! posted to the ledger by the ledger-writer (LED-20, LED-21).
//!
//! - [`FundingFeed`]: the symbols and their [`PremiumSampler`]s; [`FundingFeed::on_mark`] is pure and
//!   driven by the mark log in order, so the samples and rates follow from the recorded marks and a
//!   replay gives the same funding (RSK-23).
//! - [`settle`]: a [`FundingDue`] and the symbol's isolated positions → the [`FundingEvent`].
//! - [`FundingLog`]: the funding events on `evt.funding_<symbol>.0`, id
//!   `funding.<SYMBOL>.<fundingTime>` (EXC-26), so a funding time is recorded once; the history and
//!   the restore point of the feed (RSK-32).
//! - [`FundingDecoder`]: the ledger entries of a funding event, one per position, as the event
//!   records them (RSK-31); the risk service posts the payments through [`FundingPositions`]
//!   instead, with the margin change in one transaction (RSK-34), so no ledger-writer runs it.
//! - [`run_funding`]: the live driver on the mark log tail, over the risk service's positions
//!   ([`FundingPositions`]).

use std::future::Future;
use std::sync::Arc;

use async_trait::async_trait;
use oxb_engine_matching::{MemberId, Symbol, Ticks};
use oxb_engine_risk::{
    Amount, ContractUnits, Direction, FundingConfig, FundingError, FundingRate, IntervalRate,
    Isolated, PremiumSampler, RATE_SCALE, RiskError, funding_payments, funding_residual,
};
use oxb_infra_eventlog::{Appended, EventLog, EventLogError, Subject};
use oxb_kernel_core::AppError;
use oxb_mod_ledger_port::{AccountKey, Book, EntryKind, Owner, Side, SubBalance, WalletType};
use oxb_mod_ledger_port::{EngineAccount, EngineEntry, EngineOp, EnginePosting, EventDecoder};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::mark_feed::{MarkLog, MarkTick};

/// The engine name prefix of the funding log: `evt.funding_<symbol>.0`.
pub const ENGINE_PREFIX: &str = "funding_";

/// Why a funding step or the feed failed.
#[derive(Debug, thiserror::Error)]
pub enum FundingFeedError {
    /// The event log failed.
    #[error("funding: {0}")]
    Log(#[from] EventLogError),
    /// The sampler refused a step.
    #[error("funding: {0}")]
    Funding(#[from] FundingError),
    /// A risk value failed.
    #[error("funding: {0}")]
    Risk(#[from] RiskError),
    /// A stored event did not encode or decode.
    #[error("funding: codec: {0}")]
    Codec(String),
    /// The risk service could not give or take the positions.
    #[error("funding: positions: {0}")]
    Positions(String),
}

/// Why a funding time paid nothing (RSK-31, RSK-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    /// No mark tick at the funding time: no fresh index price (RSK-8).
    NoMark,
    /// No premium sample in the interval.
    NoSamples,
}

/// One position's payment on a funding event (RSK-31); amounts in settle minor units.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaymentRecord {
    /// The member, the position id in one-way mode (FUT-2).
    pub member_id: Uuid,
    /// `long` or `short`.
    pub direction: String,
    /// The position size, lots.
    #[serde(with = "str_num")]
    pub size: u64,
    /// The notional at the funding mark.
    pub notional: Amount,
    /// What the rate asked (rounded against the payer).
    pub due: Amount,
    /// What moved, signed: negative paid out of the margin, positive received into it.
    pub amount: Amount,
}

/// One funding time of one symbol, settled or skipped (RSK-31, RSK-33): the event on
/// `evt.funding_<symbol>.0`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FundingEvent {
    /// `funding.<SYMBOL>.<fundingTime>`: one per (symbol, funding time), the same on a replay.
    pub id: String,
    /// The perp symbol.
    pub symbol: String,
    /// The funding time, ms since the Unix epoch (a multiple of 8 h).
    pub funding_time: i64,
    /// `None` when settled, else why nothing was paid.
    pub skipped: Option<SkipReason>,
    /// Premium samples in the interval.
    pub samples: u32,
    /// The average premium, a decimal string (`0.00012345`), when sampled.
    pub premium: Option<String>,
    /// The rate, a decimal string (`0.00010000`), when sampled.
    pub rate: Option<String>,
    /// The mark at the funding time, ticks, when there was one.
    #[serde(default, with = "opt_str_num")]
    pub mark_price: Option<u64>,
    /// The index at the funding time, ticks, when there was a mark.
    #[serde(default, with = "opt_str_num")]
    pub index_price: Option<u64>,
    /// The settle asset code (`USDT`).
    pub asset: String,
    /// The settle asset id (WAL-2).
    pub asset_id: Uuid,
    /// The payments, payers first, each in member order.
    pub payments: Vec<PaymentRecord>,
    /// What the insurance fund takes: positive the payers' rounding, negative a payer's shortfall
    /// it covers.
    pub insurance: Amount,
    /// The sequence of the mark tick that closed the interval on `evt.mark_<symbol>.0`: a restart
    /// reads the mark log from it (that tick is also the next interval's first sample).
    #[serde(with = "str_num")]
    pub mark_seq: u64,
}

impl FundingEvent {
    /// The event id of `symbol` at `funding_time`.
    #[must_use]
    pub fn event_id(symbol: &str, funding_time: i64) -> String {
        format!("funding.{symbol}.{funding_time}")
    }

    /// The ledger reference of one position's payment: `funding:<symbol>:<fundingTime>:<memberId>`.
    #[must_use]
    pub fn reference(&self, member_id: Uuid) -> String {
        format!("funding:{}:{}:{member_id}", self.symbol, self.funding_time)
    }
}

/// A rate in [`RATE_SCALE`] parts as a decimal string with 8 places.
#[must_use]
pub fn rate_text(rate: FundingRate) -> String {
    Decimal::from_i128_with_scale(rate.0, 8).to_string()
}

const _: () = assert!(RATE_SCALE == 100_000_000, "rate_text assumes 8 places");

/// Integers as decimal strings on the log (JSON numbers lose precision above 2^53).
mod str_num {
    use serde::{Deserialize, Deserializer, Serializer};

    pub fn serialize<S: Serializer, T: std::fmt::Display>(v: &T, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(v)
    }

    pub fn deserialize<'de, D, T>(d: D) -> Result<T, D::Error>
    where
        D: Deserializer<'de>,
        T: std::str::FromStr,
        T::Err: std::fmt::Display,
    {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Optional integers as decimal strings.
mod opt_str_num {
    use serde::{Deserialize, Deserializer, Serializer};

    // serde's `with` passes the field by reference.
    #[allow(clippy::ref_option)]
    pub fn serialize<S: Serializer>(v: &Option<u64>, s: S) -> Result<S::Ok, S::Error> {
        match v {
            Some(v) => s.collect_str(v),
            None => s.serialize_none(),
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Option<u64>, D::Error> {
        Option::<String>::deserialize(d)?
            .map(|s| s.parse().map_err(serde::de::Error::custom))
            .transpose()
    }
}

/// A perp symbol the feed funds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundingSymbol {
    /// The perp book (`BTCUSDTPERP`).
    pub symbol: Symbol,
    /// Its contract units (FUT-1).
    pub units: ContractUnits,
    /// The settle asset code (`USDT`).
    pub asset: String,
    /// The settle asset id (WAL-2).
    pub asset_id: Uuid,
}

/// A funding time reached by the mark log: the interval's rate and the mark at that time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FundingDue {
    /// The interval that closed.
    pub interval: IntervalRate,
    /// The mark and index at the funding time, `None` when the mark log has no tick at it.
    pub mark: Option<(Ticks, Ticks)>,
    /// The sequence of the mark tick that closed the interval.
    pub mark_seq: u64,
}

/// The symbols of a risk shard and their samplers.
#[derive(Debug, Clone)]
pub struct FundingFeed {
    config: FundingConfig,
    symbols: Vec<(FundingSymbol, Option<PremiumSampler>)>,
}

impl FundingFeed {
    /// A feed over `symbols` with no history: each symbol's first interval opens at its first mark
    /// tick and ends at the next funding time after it.
    #[must_use]
    pub fn new(config: FundingConfig, symbols: Vec<FundingSymbol>) -> Self {
        Self {
            config,
            symbols: symbols.into_iter().map(|s| (s, None)).collect(),
        }
    }

    /// The config.
    #[must_use]
    pub const fn config(&self) -> FundingConfig {
        self.config
    }

    /// The symbols funded.
    pub fn symbols(&self) -> impl Iterator<Item = &FundingSymbol> {
        self.symbols.iter().map(|(s, _)| s)
    }

    /// Opens symbol number `i`'s interval after the funding event `last` (a restart): the next
    /// interval ends one interval later and is rebuilt from the mark ticks from `last.mark_seq` on
    /// (the closing tick is also the next interval's first sample).
    ///
    /// # Errors
    /// [`FundingFeedError::Funding`] when `last.funding_time` is not a funding time.
    pub fn resume(&mut self, i: usize, last: &FundingEvent) -> Result<(), FundingFeedError> {
        let next = last.funding_time.saturating_add(self.config.interval_ms());
        if let Some((_, sampler)) = self.symbols.get_mut(i) {
            *sampler = Some(PremiumSampler::new(self.config, next)?);
        }
        Ok(())
    }

    /// The next funding time of symbol number `i` and its rate estimate from the samples so far
    /// (RSK-32); `None` before the first mark tick, the rate `None` before the first sample.
    #[must_use]
    pub fn estimate(&self, i: usize) -> Option<(i64, Option<FundingRate>)> {
        let sampler = self.symbols.get(i)?.1.as_ref()?;
        Some((sampler.next_funding_ms(), sampler.estimate()))
    }

    /// Feeds the mark tick `tick` (sequence `seq` of the symbol's mark log) to symbol number `i`,
    /// in log order. Every funding time the tick reaches closes its interval: at the tick's own
    /// time with this mark, a funding time the log has no tick at with none (skipped, RSK-33).
    /// Then the tick is sampled into the open interval when it falls on a sample time.
    ///
    /// # Errors
    /// [`FundingFeedError::Funding`] for a tick out of order or a zero index; the sampler may have
    /// closed the funding times before it.
    pub fn on_mark(
        &mut self,
        i: usize,
        tick: &MarkTick,
        seq: u64,
    ) -> Result<Vec<FundingDue>, FundingFeedError> {
        let config = self.config;
        let Some((_, slot)) = self.symbols.get_mut(i) else {
            return Ok(Vec::new());
        };
        let at = tick.at_ms;
        let sampler = match slot {
            Some(s) => s,
            None => slot.insert(PremiumSampler::new(config, config.next_funding_after(at))?),
        };
        let mut due = Vec::new();
        while at >= sampler.next_funding_ms() {
            let funding_ms = sampler.next_funding_ms();
            let interval = sampler.close(funding_ms)?;
            let mark =
                (at == funding_ms).then_some((Ticks(tick.mark_price), Ticks(tick.index_price)));
            due.push(FundingDue {
                interval,
                mark,
                mark_seq: seq,
            });
        }
        sampler.sample(at, Ticks(tick.mark_price), Ticks(tick.index_price))?;
        Ok(due)
    }
}

/// The funding event of `due` for `sym` over its isolated positions in member order (RSK-31): no
/// mark or no sample → skipped with its reason and no payment; else the rate's payments, payers
/// first, and the insurance fund's residual.
///
/// # Errors
/// [`FundingFeedError::Risk`] for a zero mark or an overflow.
pub fn settle(
    sym: &FundingSymbol,
    due: &FundingDue,
    positions: impl IntoIterator<Item = (MemberId, Isolated)>,
) -> Result<FundingEvent, FundingFeedError> {
    let symbol = sym.symbol.as_str();
    let funding_time = due.interval.funding_ms;
    let mut event = FundingEvent {
        id: FundingEvent::event_id(symbol, funding_time),
        symbol: symbol.to_owned(),
        funding_time,
        skipped: None,
        samples: due.interval.samples,
        premium: due.interval.premium.map(rate_text),
        rate: due.interval.rate.map(rate_text),
        mark_price: due.mark.map(|(m, _)| m.0),
        index_price: due.mark.map(|(_, x)| x.0),
        asset: sym.asset.clone(),
        asset_id: sym.asset_id,
        payments: Vec::new(),
        insurance: Amount::ZERO,
        mark_seq: due.mark_seq,
    };
    let Some((mark, _)) = due.mark else {
        event.skipped = Some(SkipReason::NoMark);
        return Ok(event);
    };
    let Some(rate) = due.interval.rate else {
        event.skipped = Some(SkipReason::NoSamples);
        return Ok(event);
    };
    let mut payments = funding_payments(sym.units, mark, rate, positions)?;
    event.insurance = funding_residual(&payments)?;
    // Payers first (a stable sort keeps member order on each side).
    payments.sort_by_key(|p| p.amount.minor() > 0);
    event.payments = payments
        .into_iter()
        .map(|p| PaymentRecord {
            member_id: Uuid::from_u128(p.member.0),
            direction: match p.direction {
                Direction::Long => "long",
                Direction::Short => "short",
            }
            .to_owned(),
            size: p.size.0,
            notional: p.notional,
            due: p.due,
            amount: p.amount,
        })
        .collect();
    Ok(event)
}

/// The funding events of each symbol on the engines' event log.
#[derive(Clone)]
pub struct FundingLog {
    log: Arc<dyn EventLog>,
}

impl FundingLog {
    /// The funding log over `log`.
    #[must_use]
    pub fn new(log: Arc<dyn EventLog>) -> Self {
        Self { log }
    }

    /// The subject of `symbol`'s funding events, `evt.funding_<symbol>.0` (lowercase, EXC-21).
    ///
    /// # Errors
    /// [`FundingFeedError::Log`] for a symbol the subject form refuses.
    pub fn subject(symbol: &str) -> Result<Subject, FundingFeedError> {
        let engine = format!("{ENGINE_PREFIX}{}", symbol.to_ascii_lowercase());
        Ok(Subject::evt(&engine, 0)?)
    }

    /// Appends `event`; an event whose id is already stored is not added again (EXC-26), so a
    /// funding time is recorded and paid once.
    ///
    /// # Errors
    /// [`FundingFeedError::Log`], [`FundingFeedError::Codec`].
    pub async fn append(&self, event: &FundingEvent) -> Result<Appended, FundingFeedError> {
        let subject = Self::subject(&event.symbol)?;
        let payload =
            serde_json::to_vec(event).map_err(|e| FundingFeedError::Codec(e.to_string()))?;
        Ok(self.log.append(&subject, &event.id, &payload, None).await?)
    }

    /// The newest funding event of `symbol`, `None` before the first.
    ///
    /// # Errors
    /// [`FundingFeedError::Log`], [`FundingFeedError::Codec`].
    pub async fn latest(&self, symbol: &str) -> Result<Option<FundingEvent>, FundingFeedError> {
        Ok(self.history(symbol, 1).await?.pop())
    }

    /// The newest `first` funding events of `symbol`, newest first (RSK-32).
    ///
    /// # Errors
    /// [`FundingFeedError::Log`], [`FundingFeedError::Codec`].
    pub async fn history(
        &self,
        symbol: &str,
        first: usize,
    ) -> Result<Vec<FundingEvent>, FundingFeedError> {
        let subject = Self::subject(symbol)?;
        let last = self.log.last_seq(&subject).await?;
        if last == 0 || first == 0 {
            return Ok(Vec::new());
        }
        let take = u64::try_from(first).unwrap_or(u64::MAX).min(last);
        let from = last - take + 1;
        let mut reader = self.log.read(&subject, from).await?;
        let mut out = Vec::new();
        while let Some(record) = reader.next().await {
            let record = record?;
            out.push(decode(&record.payload)?);
            if record.seq >= last {
                break;
            }
        }
        out.reverse();
        Ok(out)
    }
}

fn decode(payload: &[u8]) -> Result<FundingEvent, FundingFeedError> {
    serde_json::from_slice(payload).map_err(|e| FundingFeedError::Codec(e.to_string()))
}

/// The ledger entries of a funding event (RSK-31): one `funding` entry per payment, payers first,
/// between the member's futures margin (`futures` / `locked`, the isolated margin) and the
/// insurance fund (`insurance:<asset>`), which passes the payers' money to the receivers and keeps
/// or covers the residual. The ledger-writer keys them `<engine>:<shard>:<seq>:<index>` (LED-20)
/// and the event is stored once per (symbol, funding time), so each position is paid once.
#[derive(Debug, Clone, Copy, Default)]
pub struct FundingDecoder;

impl EventDecoder for FundingDecoder {
    fn ops(&self, payload: &[u8]) -> Result<Vec<EngineOp>, AppError> {
        let event = decode(payload).map_err(AppError::internal)?;
        let account = |owner: Owner, sub_balance| AccountKey {
            owner,
            asset_id: event.asset_id,
            book: Book::Real,
            wallet_type: WalletType::Futures,
            sub_balance,
        };
        let fund = account(
            Owner::System(format!("insurance:{}", event.asset)),
            SubBalance::Available,
        );
        let mut out = Vec::with_capacity(event.payments.len());
        for p in &event.payments {
            let amount = p.amount.minor();
            if amount == 0 {
                continue;
            }
            let member = account(Owner::Member(p.member_id), SubBalance::Locked);
            let abs = Amount::from_minor(
                amount
                    .unsigned_abs()
                    .try_into()
                    .map_err(AppError::internal)?,
            );
            let (member_side, fund_side) = if amount < 0 {
                (Side::Debit, Side::Credit)
            } else {
                (Side::Credit, Side::Debit)
            };
            out.push(EngineOp::Post(EngineEntry {
                kind: EntryKind::Funding,
                reference: Some(event.reference(p.member_id)),
                postings: vec![
                    EnginePosting {
                        account: EngineAccount::Key(member),
                        side: member_side,
                        amount: abs,
                    },
                    EnginePosting {
                        account: EngineAccount::Key(fund.clone()),
                        side: fund_side,
                        amount: abs,
                    },
                ],
            }));
        }
        Ok(out)
    }
}

/// The isolated positions the risk service holds, and where it takes a funding event's payments.
#[async_trait]
pub trait FundingPositions: Send + Sync {
    /// The open isolated positions of `symbol` in member order, as held when the funding mark
    /// arrives.
    async fn positions(
        &self,
        symbol: &Symbol,
    ) -> Result<Vec<(MemberId, Isolated)>, FundingFeedError>;

    /// Applies the event's payments to the positions with their ledger entries, once per (symbol,
    /// funding time) (RSK-34): called after each append of the event, a duplicate included, and
    /// for the newest stored event at start, so a crash between the append and the payments
    /// loses nothing.
    async fn apply(&self, event: &FundingEvent) -> Result<(), FundingFeedError>;
}

/// Wait before a symbol's feed that failed starts again from its newest funding event.
pub const FUNDING_RETRY: std::time::Duration = std::time::Duration::from_secs(5);

/// Runs the funding feed until `stop` resolves: per symbol, resumes after its newest funding event
/// (applying its payments again, a no-op once applied, RSK-34) or opens at its first mark tick,
/// follows its mark log in order, and at each funding time settles, appends the event and hands
/// the payments to `positions`. A symbol whose step fails is logged and starts again from its
/// newest funding event after [`FUNDING_RETRY`]; the others go on.
///
/// # Errors
/// None today; the signature keeps the restore errors of a caller that wants them.
pub async fn run_funding(
    feed: FundingFeed,
    log: Arc<dyn EventLog>,
    positions: Arc<dyn FundingPositions>,
    stop: impl Future<Output = ()>,
) -> Result<(), FundingFeedError> {
    let funding = FundingLog::new(log.clone());
    let mut tasks = tokio::task::JoinSet::new();
    for (sym, _) in &feed.symbols {
        let sym = sym.clone();
        let config = feed.config;
        let (log, funding, positions) = (log.clone(), funding.clone(), positions.clone());
        tasks.spawn(async move {
            loop {
                let one = FundingFeed::new(config, vec![sym.clone()]);
                if let Err(e) = resume_and_follow(one, log.as_ref(), &funding, positions.as_ref()).await {
                    tracing::error!(symbol = %sym.symbol, error = %e, "funding: feed stopped; restarting");
                }
                tokio::time::sleep(FUNDING_RETRY).await;
            }
        });
    }
    stop.await;
    tasks.abort_all();
    Ok(())
}

/// One run of a single-symbol feed: the restore after the newest funding event, then the mark log.
async fn resume_and_follow(
    mut feed: FundingFeed,
    log: &dyn EventLog,
    funding: &FundingLog,
    positions: &dyn FundingPositions,
) -> Result<(), FundingFeedError> {
    let Some((sym, _)) = feed.symbols.first() else {
        return Ok(());
    };
    let symbol = sym.symbol.clone();
    let from = match funding.latest(symbol.as_str()).await? {
        Some(last) => {
            positions.apply(&last).await?;
            feed.resume(0, &last)?;
            last.mark_seq
        }
        None => 1,
    };
    follow(feed, from, log, funding, positions).await
}

async fn follow(
    mut feed: FundingFeed,
    from: u64,
    log: &dyn EventLog,
    funding: &FundingLog,
    positions: &dyn FundingPositions,
) -> Result<(), FundingFeedError> {
    let Some((sym, _)) = feed.symbols.first() else {
        return Ok(());
    };
    let sym = sym.clone();
    let subject = MarkLog::subject(sym.symbol.as_str())
        .map_err(|e| FundingFeedError::Codec(e.to_string()))?;
    let mut reader = log.read(&subject, from).await?;
    while let Some(record) = reader.next().await {
        let record = record?;
        let tick: MarkTick = serde_json::from_slice(&record.payload)
            .map_err(|e| FundingFeedError::Codec(e.to_string()))?;
        for due in feed.on_mark(0, &tick, record.seq)? {
            let held = positions.positions(&sym.symbol).await?;
            let event = settle(&sym, &due, held)?;
            funding.append(&event).await?;
            positions.apply(&event).await?;
            tracing::info!(symbol = %sym.symbol, funding_time = event.funding_time,
                rate = ?event.rate, skipped = ?event.skipped, payments = event.payments.len(), "funding");
        }
    }
    Ok(())
}
