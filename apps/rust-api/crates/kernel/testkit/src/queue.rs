//! The queue fake of every suite (ENG-440, ENG-442): records what was enqueued and cancelled,
//! can be told to fail, and can run a job inline instead of recording it.

use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use oxb_infra_queue::{BoxFuture, EnqueueOptions, Queue, QueueError};
use serde_json::Value;

/// One enqueue the queue saw.
#[derive(Debug, Clone)]
pub struct Enqueued {
    /// The job name.
    pub name: String,
    /// The payload as sent.
    pub payload: Value,
    /// The options as sent (delay, dedupe id, ...).
    pub opts: EnqueueOptions,
}

/// Which enqueues fail.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum QueueFail {
    /// None.
    #[default]
    Never,
    /// Every one, with [`QueueError::Backend`].
    Always,
    /// Every one, with [`QueueError::Closed`].
    Closed,
    /// The jobs whose name contains the text.
    OnName(&'static str),
}

/// Runs a job at once: `Some` takes the job (it is not recorded), `None` leaves it to be recorded.
type Inline =
    Box<dyn Fn(&str, &Value) -> Option<BoxFuture<'static, Result<(), QueueError>>> + Send + Sync>;

/// A queue that records instead of running. An enqueue answers the dedupe id, or `job`.
#[derive(Default)]
pub struct RecordingQueue {
    /// The recorded enqueues, oldest first.
    pub jobs: Mutex<Vec<Enqueued>>,
    /// The cancelled job ids.
    pub cancelled: Mutex<Vec<String>>,
    fail: Mutex<QueueFail>,
    delay: Duration,
    inline: OnceLock<Inline>,
}

impl RecordingQueue {
    /// A queue that fails as `fail` says.
    pub fn failing(fail: QueueFail) -> Self {
        let q = Self::default();
        q.set_fail(fail);
        q
    }

    /// Slows every enqueue (keeps the caller's transaction open).
    #[must_use]
    pub fn slow(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// Changes which enqueues fail.
    pub fn set_fail(&self, fail: QueueFail) {
        *self.fail.lock().unwrap() = fail;
    }

    /// Runs the jobs `run` takes at once; it can be set one time.
    pub fn run_inline(
        &self,
        run: impl Fn(&str, &Value) -> Option<BoxFuture<'static, Result<(), QueueError>>>
        + Send
        + Sync
        + 'static,
    ) {
        assert!(self.inline.set(Box::new(run)).is_ok(), "inline set twice");
    }

    /// The recorded enqueues of one job.
    pub fn named(&self, name: &str) -> Vec<Enqueued> {
        let jobs = self.jobs.lock().unwrap();
        jobs.iter().filter(|j| j.name == name).cloned().collect()
    }

    /// Removes the recorded enqueues of one job and returns their payloads.
    pub fn taken(&self, name: &str) -> Vec<Value> {
        let mut jobs = self.jobs.lock().unwrap();
        let (hit, rest): (Vec<_>, Vec<_>) = jobs.drain(..).partition(|j| j.name == name);
        *jobs = rest;
        hit.into_iter().map(|j| j.payload).collect()
    }

    /// The names of the recorded enqueues.
    pub fn names(&self) -> Vec<String> {
        let jobs = self.jobs.lock().unwrap();
        jobs.iter().map(|j| j.name.clone()).collect()
    }

    /// The dedupe ids of the recorded enqueues that have one.
    pub fn dedupe_ids(&self) -> Vec<String> {
        let jobs = self.jobs.lock().unwrap();
        jobs.iter()
            .filter_map(|j| j.opts.dedupe_id.clone())
            .collect()
    }
}

impl Queue for RecordingQueue {
    fn enqueue<'a>(
        &'a self,
        name: &'a str,
        payload: Value,
        opts: EnqueueOptions,
    ) -> BoxFuture<'a, Result<String, QueueError>> {
        let fail = *self.fail.lock().unwrap();
        let id = opts.dedupe_id.clone().unwrap_or_else(|| "job".to_owned());
        let failure = match fail {
            QueueFail::Closed => Some(QueueError::Closed),
            QueueFail::Always => Some(QueueError::Backend("down".into())),
            QueueFail::OnName(t) if name.contains(t) => Some(QueueError::Backend("down".into())),
            _ => None,
        };
        let mut run = None;
        if failure.is_none() {
            run = self.inline.get().and_then(|f| f(name, &payload));
            if run.is_none() {
                self.jobs.lock().unwrap().push(Enqueued {
                    name: name.to_owned(),
                    payload,
                    opts,
                });
            }
        }
        Box::pin(async move {
            if !self.delay.is_zero() {
                tokio::time::sleep(self.delay).await;
            }
            if let Some(e) = failure {
                return Err(e);
            }
            if let Some(run) = run {
                run.await?;
            }
            Ok(id)
        })
    }

    fn cancel<'a>(&'a self, id: &'a str) -> BoxFuture<'a, Result<(), QueueError>> {
        self.cancelled.lock().unwrap().push(id.to_owned());
        Box::pin(std::future::ready(Ok(())))
    }
}
