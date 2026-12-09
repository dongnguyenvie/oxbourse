//! [`LedgerWriter`]: the ledger-writer service (EXC-20) of one engine event subject. It reads
//! `evt.<engine>.<shard>` from the event log (EXC-21) after its stored cursor, turns each event into
//! ledger entries through the engine's [`EventDecoder`], and posts up to [`BATCH_MAX`] events per
//! transaction with the cursor moved in that same transaction (LED-21, LED-22). Each entry's key is
//! `<engine>:<shard>:<seq>` (LED-20), so a replay after a crash posts nothing twice. An entry may
//! take parts of open holds found by their reference, and an event may release what a hold has
//! left when its order leaves the engine (LED-13).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use oxb_infra_eventlog::{EventLog, Record, Subject};
use oxb_kernel_core::{AppError, Clock};
use oxb_kernel_db::{Db, Tx};
use oxb_mod_ledger_port::{
    AccountKey, Amount, EntryKind, HoldCapture, NewEntry, NewPosting, Owner, Side, SubBalance, Uuid,
};
use tokio::sync::mpsc;

use crate::app::Ledger;
use crate::infra;

/// Most events applied in one transaction (LED-21): small, so the shared rows a batch locks (a
/// member's balances, the `fees` account) are held only briefly.
pub const BATCH_MAX: usize = 100;

/// The account of an engine posting (LED-13, LED-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineAccount {
    /// The account of this key, opened on first use.
    Key(AccountKey),
    /// The `locked` account of the open hold with this reference; the posting is a debit and its
    /// amount is captured from the hold (LED-13).
    Hold(String),
    /// The account of `owner` and `sub_balance` in the asset, book and wallet of the open hold
    /// with reference `hold`.
    BesideHold {
        hold: String,
        owner: Owner,
        sub_balance: SubBalance,
    },
}

/// One posting an engine event asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnginePosting {
    pub account: EngineAccount,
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

/// What an engine event asks of the ledger; each takes the next key of the event (LED-22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineOp {
    /// Post this entry.
    Post(EngineEntry),
    /// Release what the open hold with this reference has left (LED-11, LED-13); none open → no-op.
    Release(String),
}

/// Turns one engine event into what it asks of the ledger (nothing for an event that moves no
/// money). Each engine supplies its own; it is pure, so a replay decodes the same operations.
pub trait EventDecoder: Send + Sync {
    /// The operations of the event `payload`, in order.
    ///
    /// # Errors
    /// An event that cannot be decoded: the writer stops (LED-22).
    fn ops(&self, payload: &[u8]) -> Result<Vec<EngineOp>, AppError>;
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

    /// Applies one batch in one transaction: every entry of every event, then the cursor. The
    /// events are decoded first and every hold and balance row the batch touches is locked up
    /// front in the global order of LED-21 (open holds by id, then balances by account id), so a
    /// batch never waits on a row while holding one a member posting (`place_hold`, a release)
    /// needs before it.
    async fn apply(&self, batch: &[Record], name: &str) -> Result<(), AppError> {
        let Some(last) = batch.last().map(|r| r.seq) else {
            return Ok(());
        };
        let mut decoded = Vec::with_capacity(batch.len());
        for record in batch {
            let ops = self.decoder.ops(&record.payload).inspect_err(|err| {
                tracing::error!(subject = name, seq = record.seq, error = %err, "ledger-writer could not decode an engine event");
            })?;
            decoded.push((record.seq, ops));
        }
        let mut tx = self.db.begin().await?;
        self.lock_batch(&mut tx, &decoded).await?;
        let mut applied = 0usize;
        for (seq, ops) in decoded {
            for (index, op) in ops.into_iter().enumerate() {
                let key = entry_key(&self.subject, seq, index);
                self.apply_op(&mut tx, op, key).await.inspect_err(|err| {
                    tracing::error!(subject = name, seq, error = %err, "ledger-writer refused an engine event");
                })?;
                applied += 1;
            }
        }
        infra::set_writer_cursor(&mut tx, name, last, self.clock.now()).await?;
        tx.commit().await?;
        tracing::debug!(
            subject = name,
            last_seq = last,
            events = batch.len(),
            ops = applied,
            "ledger-writer batch"
        );
        Ok(())
    }

    /// Locks, in the LED-21 order, the open holds the batch names and then the balance rows of
    /// every account its operations will post to (opening accounts first used). A hold not open
    /// is skipped here: [`Self::apply_op`] refuses or skips it as before.
    async fn lock_batch(
        &self,
        tx: &mut Tx<'_>,
        decoded: &[(u64, Vec<EngineOp>)],
    ) -> Result<(), AppError> {
        let mut references: BTreeSet<String> = BTreeSet::new();
        for op in decoded.iter().flat_map(|(_, ops)| ops) {
            match op {
                EngineOp::Post(e) => {
                    for p in &e.postings {
                        match &p.account {
                            EngineAccount::Key(_) => {}
                            EngineAccount::Hold(r) | EngineAccount::BesideHold { hold: r, .. } => {
                                references.insert(r.clone());
                            }
                        }
                    }
                }
                EngineOp::Release(r) => {
                    references.insert(r.clone());
                }
            }
        }
        let references: Vec<String> = references.into_iter().collect();
        let holds: HashMap<String, infra::OpenHold> =
            infra::lock_open_holds_by_references(tx, &references)
                .await?
                .into_iter()
                .collect();
        let mut accounts: BTreeSet<Uuid> = BTreeSet::new();
        for op in decoded.iter().flat_map(|(_, ops)| ops) {
            match op {
                EngineOp::Post(e) => {
                    for p in &e.postings {
                        match &p.account {
                            EngineAccount::Key(key) => {
                                accounts.insert(self.ledger.account(tx, key).await?);
                            }
                            EngineAccount::Hold(r) => {
                                if let Some(open) = holds.get(r) {
                                    accounts.insert(open.hold.locked_account_id);
                                }
                            }
                            EngineAccount::BesideHold {
                                hold,
                                owner,
                                sub_balance,
                            } => {
                                if let Some(open) = holds.get(hold) {
                                    let key = AccountKey {
                                        owner: owner.clone(),
                                        asset_id: open.asset_id,
                                        book: open.book,
                                        wallet_type: open.wallet_type,
                                        sub_balance: *sub_balance,
                                    };
                                    accounts.insert(self.ledger.account(tx, &key).await?);
                                }
                            }
                        }
                    }
                }
                EngineOp::Release(r) => {
                    if let Some(open) = holds.get(r) {
                        accounts.insert(open.hold.available_account_id);
                        accounts.insert(open.hold.locked_account_id);
                    }
                }
            }
        }
        let accounts: Vec<Uuid> = accounts.into_iter().collect();
        infra::lock_balances(tx, &accounts).await?;
        Ok(())
    }

    async fn apply_op(&self, tx: &mut Tx<'_>, op: EngineOp, key: String) -> Result<(), AppError> {
        match op {
            EngineOp::Post(e) => {
                let (entry, captures) = self.resolve(tx, e, key).await?;
                self.ledger.post_capturing(tx, &entry, &captures).await?;
            }
            EngineOp::Release(reference) => {
                if let Some(open) = infra::lock_open_hold_by_reference(tx, &reference).await? {
                    self.ledger.release_hold(tx, open.hold.id, &key).await?;
                }
            }
        }
        Ok(())
    }

    /// The entry with its accounts found, and the hold parts its `Hold` postings take.
    async fn resolve(
        &self,
        tx: &mut Tx<'_>,
        e: EngineEntry,
        idempotency_key: String,
    ) -> Result<(NewEntry, Vec<HoldCapture>), AppError> {
        let mut holds: HashMap<String, infra::OpenHold> = HashMap::new();
        let mut postings = Vec::with_capacity(e.postings.len());
        let mut captures = Vec::new();
        for p in e.postings {
            let account_id = match p.account {
                EngineAccount::Key(key) => self.ledger.account(tx, &key).await?,
                EngineAccount::Hold(reference) => {
                    if p.side != Side::Debit {
                        return Err(AppError::internal("a hold posting is a debit"));
                    }
                    let open = open_hold(tx, &mut holds, reference).await?;
                    captures.push(HoldCapture {
                        hold_id: open.hold.id,
                        amount: p.amount,
                    });
                    open.hold.locked_account_id
                }
                EngineAccount::BesideHold {
                    hold,
                    owner,
                    sub_balance,
                } => {
                    let open = open_hold(tx, &mut holds, hold).await?;
                    let key = AccountKey {
                        owner,
                        asset_id: open.asset_id,
                        book: open.book,
                        wallet_type: open.wallet_type,
                        sub_balance,
                    };
                    self.ledger.account(tx, &key).await?
                }
            };
            postings.push(NewPosting {
                account_id,
                side: p.side,
                amount: p.amount,
            });
        }
        Ok((
            NewEntry {
                idempotency_key,
                kind: e.kind,
                reference: e.reference,
                reverses_entry_id: None,
                postings,
            },
            captures,
        ))
    }
}

/// The open hold of `reference`, locked once per entry; none open is refused (the event names a
/// hold its order must have, LED-22).
async fn open_hold<'h>(
    tx: &mut Tx<'_>,
    holds: &'h mut HashMap<String, infra::OpenHold>,
    reference: String,
) -> Result<&'h infra::OpenHold, AppError> {
    if !holds.contains_key(&reference) {
        let open = infra::lock_open_hold_by_reference(tx, &reference)
            .await?
            .ok_or_else(|| AppError::internal(format!("no open hold {reference}")))?;
        holds.insert(reference.clone(), open);
    }
    holds
        .get(&reference)
        .ok_or_else(|| AppError::internal("hold cache"))
}
