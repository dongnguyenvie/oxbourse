//! Funding of the `risk` service (RSK-30..33): the premium of each symbol sampled each minute from
//! the recorded mark ticks (`evt.mark_<symbol>.0`, RSK-8), the rate at each 8 h funding time and the
//! payments between longs and shorts, recorded once per (symbol, funding time) on the event log and
//! applied with their ledger entries by the risk service (RSK-34; no ledger-writer posts funding).
//!
//! - [`FundingFeed`]: the symbols and their [`PremiumSampler`]s; [`FundingFeed::on_mark`] is pure and
//!   driven by the mark log in order, so the samples and rates follow from the recorded marks and a
//!   replay gives the same funding (RSK-23).
//! - [`settle`]: a [`FundingDue`] and the symbol's isolated positions → the [`FundingEvent`].
//! - [`FundingLog`]: the funding events on `evt.funding_<symbol>.0`, id
//!   `funding.<SYMBOL>.<fundingTime>` (EXC-26), so a funding time is recorded once; the history and
//!   the restore point of the feed (RSK-32).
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
    /// The feed reached the funding time more than [`FUNDING_SETTLE_MAX_DELAY_MS`] after it (a
    /// catch-up after downtime): the positions as held then are not known, so nothing is paid.
    Late,
}

/// How long after a funding time its event may still pay the positions as held (RSK-33): longer
/// than the mark's close window (one sample interval) plus the feed's restart wait.
pub const FUNDING_SETTLE_MAX_DELAY_MS: i64 = 120_000;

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

    #[allow(
        clippy::ref_option,
        reason = "serde's `with` passes the field by reference"
    )]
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

    /// Whether a funding time reached at wall-clock `now_ms` is past
    /// [`FUNDING_SETTLE_MAX_DELAY_MS`] (RSK-33): the positions held now are not those held then.
    #[must_use]
    pub const fn is_late(funding_ms: i64, now_ms: i64) -> bool {
        now_ms.saturating_sub(funding_ms) > FUNDING_SETTLE_MAX_DELAY_MS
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
    /// in log order. Every funding time the tick reaches closes its interval on this tick (RSK-33):
    /// with this mark when the tick is less than one sample interval after the funding time (a
    /// step at the funding time that was late or failed does not skip the interval), else with
    /// none (no mark around the funding time: skipped `noMark`). Then the tick is sampled into the
    /// open interval when it falls on a sample time.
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
            let mark = (at.saturating_sub(funding_ms) < config.sample_ms())
                .then_some((Ticks(tick.mark_price), Ticks(tick.index_price)));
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
/// first, and the insurance fund's residual. `positions` is `None` when the feed reached the
/// funding time too late to know them ([`FundingFeed::is_late`]): skipped `late` (RSK-33).
///
/// # Errors
/// [`FundingFeedError::Risk`] for a zero mark or an overflow.
pub fn settle(
    sym: &FundingSymbol,
    due: &FundingDue,
    positions: Option<Vec<(MemberId, Isolated)>>,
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
    let Some(positions) = positions else {
        event.skipped = Some(SkipReason::Late);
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
            // the positions as held at the funding time: only while the feed is on time (RSK-33)
            let held = if FundingFeed::is_late(due.interval.funding_ms, now_ms()) {
                None
            } else {
                Some(positions.positions(&sym.symbol).await?)
            };
            let event = settle(&sym, &due, held)?;
            funding.append(&event).await?;
            positions.apply(&event).await?;
            tracing::info!(symbol = %sym.symbol, funding_time = event.funding_time,
                rate = ?event.rate, skipped = ?event.skipped, payments = event.payments.len(), "futures: funding");
        }
    }
    Ok(())
}

/// Wall clock, ms since the Unix epoch.
fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const H8: i64 = 8 * 3_600_000;

    fn tick(at_ms: i64) -> MarkTick {
        MarkTick {
            id: MarkTick::event_id("BTCUSDTPERP", at_ms),
            symbol: "BTCUSDTPERP".into(),
            at_ms,
            mark_price: 500_100,
            index_price: 500_000,
            basis: 0,
            basis_ema: 0,
            source: "none".into(),
            index_id: String::new(),
            degraded: false,
        }
    }

    fn feed() -> FundingFeed {
        FundingFeed::new(
            FundingConfig::default(),
            vec![FundingSymbol {
                symbol: Symbol::new("BTCUSDTPERP").unwrap(),
                units: ContractUnits::new(100).unwrap(),
                asset: "USDT".into(),
                asset_id: Uuid::nil(),
            }],
        )
    }

    /// The funding times `ticks` close, with whether each had a mark.
    fn closes(ticks: &[i64]) -> Vec<(i64, bool)> {
        let mut f = feed();
        let mut out = Vec::new();
        for (seq, at) in (1_u64..).zip(ticks) {
            for due in f.on_mark(0, &tick(*at), seq).unwrap() {
                out.push((due.interval.funding_ms, due.mark.is_some()));
            }
        }
        out
    }

    #[test]
    fn a_late_or_failed_step_at_the_funding_time_never_skips_the_interval() {
        // RSK-33: the step at 08:00:00 is late (08:00:00.250) or failed; the first tick after it
        // closes the interval with its mark
        assert_eq!(closes(&[H8 - 60_000, H8]), vec![(H8, true)]);
        assert_eq!(closes(&[H8 - 60_000, H8 + 250]), vec![(H8, true)]);
        assert_eq!(closes(&[H8 - 60_000, H8 + 59_750]), vec![(H8, true)]);
        // no mark in the minute after the funding time: noMark
        assert_eq!(closes(&[H8 - 60_000, H8 + 60_000]), vec![(H8, false)]);
        // a gap over two funding times: the earlier one had no mark around it
        assert_eq!(
            closes(&[H8 - 60_000, 2 * H8 + 250]),
            vec![(H8, false), (2 * H8, true)]
        );
    }

    #[test]
    fn a_funding_time_reached_too_late_pays_nothing() {
        // RSK-33: a catch-up does not pay today's positions for a past funding time
        assert!(!FundingFeed::is_late(H8, H8 + FUNDING_SETTLE_MAX_DELAY_MS));
        assert!(FundingFeed::is_late(
            H8,
            H8 + FUNDING_SETTLE_MAX_DELAY_MS + 1
        ));
        let mut f = feed();
        let mut sampled = f.on_mark(0, &tick(H8 - 60_000), 1).unwrap();
        sampled.extend(f.on_mark(0, &tick(H8), 2).unwrap());
        let due = sampled.pop().unwrap();
        let sym = f.symbols().next().unwrap().clone();
        let event = settle(&sym, &due, None).unwrap();
        assert_eq!(event.skipped, Some(SkipReason::Late));
        assert!(event.payments.is_empty());
        assert!(event.rate.is_some(), "the rate is still recorded");
        let on_time = settle(&sym, &due, Some(Vec::new())).unwrap();
        assert_eq!(on_time.skipped, None);
    }
}
