//! [`LedgerWriter`]: the ledger-writer service (EXC-20) of one engine event subject. It reads
//! `evt.<engine>.<shard>` from the event log (EXC-21) after its stored cursor, turns each event into
//! ledger entries through the engine's [`EventDecoder`], and posts up to [`BATCH_MAX`] events per
//! transaction with the cursor moved in that same transaction (LED-21, LED-22). Each entry's key is
//! `<engine>:<shard>:<seq>` (LED-20), so a replay after a crash posts nothing twice.

use std::sync::Arc;

use oxb_infra_eventlog::{EventLog, Record, Subject};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_mod_ledger_port::{AccountKey, Amount, EntryKind, NewEntry, NewPosting, Side};
use tokio::sync::mpsc;

use crate::app::Ledger;
use crate::infra;

/// Most events applied in one transaction (LED-21).
pub const BATCH_MAX: usize = 500;

/// One posting an engine event asks for: the account by its key, opened on first use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnginePosting {
    pub account: AccountKey,
    pub side: Side,
    pub amount: Amount,
}

/// One entry an engine event asks for; the writer gives it its key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineEntry {
    pub kind: EntryKind,
    pub reference: Option<String>,
    pub postings: Vec<EnginePosting>,
}

/// Turns one engine event into its ledger entries (none for an event that moves no money). Each
/// engine supplies its own; it is pure, so a replay decodes the same entries.
pub trait EventDecoder: Send + Sync {
    /// The entries of the event `payload`.
    ///
    /// # Errors
    /// An event that cannot be decoded: the writer stops (LED-22).
    fn entries(&self, payload: &[u8]) -> Result<Vec<EngineEntry>, AppError>;
}

/// The idempotency key of the `index`-th entry of event `seq` (LED-20): `<engine>:<shard>:<seq>`,
/// then `:<index>` for the second entry on.
#[must_use]
pub fn entry_key(subject: &Subject, seq: u64, index: usize) -> String {
    if index == 0 {
        format!("{}:{}:{seq}", subject.engine(), subject.shard())
    } else {
        format!("{}:{}:{seq}:{index}", subject.engine(), subject.shard())
    }
}

/// The ledger-writer of one event subject.
pub struct LedgerWriter {
    db: Db,
    clock: Arc<dyn Clock>,
    ledger: Arc<Ledger>,
    log: Arc<dyn EventLog>,
    subject: Subject,
    decoder: Arc<dyn EventDecoder>,
}

impl LedgerWriter {
    /// A writer of `subject` (an `evt.*` subject) decoded by `decoder`.
    pub fn new(
        db: Db,
        clock: Arc<dyn Clock>,
        ledger: Arc<Ledger>,
        log: Arc<dyn EventLog>,
        subject: Subject,
        decoder: Arc<dyn EventDecoder>,
    ) -> Self {
        Self {
            db,
            clock,
            ledger,
            log,
            subject,
            decoder,
        }
    }

    /// Runs until the log closes or an event is refused. Never skips an event: a refused entry or
    /// an undecodable event rolls its batch back and returns the error, and the cursor stays
    /// before it (LED-22). Cancel by dropping the future.
    ///
    /// # Errors
    /// A refused entry, an undecodable event, a log or database error.
    pub async fn run(&self) -> Result<(), AppError> {
        let name = self.subject.to_string();
        let from = {
            let mut tx = self.db.begin().await?;
            let last = infra::writer_cursor(&mut tx, &name).await?;
            tx.rollback().await?;
            last + 1
        };
        let mut reader = self
            .log
            .read(&self.subject, from)
            .await
            .map_err(AppError::internal)?;
        // A pump task feeds a bounded channel, so taking a batch is cancel-safe on every driver.
        let (feed, mut records) = mpsc::channel::<Result<Record, AppError>>(BATCH_MAX * 2);
        let pump = tokio::spawn(async move {
            while let Some(r) = reader.next().await {
                if feed.send(r.map_err(AppError::internal)).await.is_err() {
                    break;
                }
            }
        });
        let out = self.drain(&mut records, &name).await;
        pump.abort();
        out
    }

    async fn drain(
        &self,
        records: &mut mpsc::Receiver<Result<Record, AppError>>,
        name: &str,
    ) -> Result<(), AppError> {
        let mut batch: Vec<Record> = Vec::with_capacity(BATCH_MAX);
        while let Some(first) = records.recv().await {
            batch.push(first?);
            while batch.len() < BATCH_MAX {
                match records.try_recv() {
                    Ok(r) => batch.push(r?),
                    Err(_) => break,
                }
            }
            self.apply(&batch, name).await?;
            batch.clear();
        }
        Ok(())
    }

    /// Applies one batch in one transaction: every entry of every event, then the cursor.
    async fn apply(&self, batch: &[Record], name: &str) -> Result<(), AppError> {
        let Some(last) = batch.last().map(|r| r.seq) else {
            return Ok(());
        };
        let mut tx = self.db.begin().await?;
        let mut entries = 0usize;
        for record in batch {
            for (index, e) in self
                .decoder
                .entries(&record.payload)?
                .into_iter()
                .enumerate()
            {
                let entry = self
                    .resolve(&mut tx, e, entry_key(&self.subject, record.seq, index))
                    .await?;
                self.ledger.post(&mut tx, &entry).await.inspect_err(|err| {
                    tracing::error!(subject = name, seq = record.seq, error = %err, "ledger-writer refused an engine event");
                })?;
                entries += 1;
            }
        }
        infra::set_writer_cursor(&mut tx, name, last, self.clock.now()).await?;
        tx.commit().await?;
        tracing::debug!(
            subject = name,
            last_seq = last,
            events = batch.len(),
            entries,
            "ledger-writer batch"
        );
        Ok(())
    }

    async fn resolve(
        &self,
        tx: &mut Tx<'_>,
        e: EngineEntry,
        idempotency_key: String,
    ) -> Result<NewEntry, AppError> {
        let mut postings = Vec::with_capacity(e.postings.len());
        for p in e.postings {
            postings.push(NewPosting {
                account_id: self.ledger.account(tx, &p.account).await?,
                side: p.side,
                amount: p.amount,
            });
        }
        Ok(NewEntry {
            idempotency_key,
            kind: e.kind,
            reference: e.reference,
            reverses_entry_id: None,
            postings,
        })
    }
}
