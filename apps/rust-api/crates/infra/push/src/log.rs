use crate::{BoxFuture, Message, PushError, Sender, Ticket};

/// Writes each notification to the log (dev only).
#[derive(Debug, Default, Clone)]
pub struct LogSender;

impl Sender for LogSender {
    fn send<'a>(&'a self, msgs: &'a [Message]) -> BoxFuture<'a, Result<Vec<Ticket>, PushError>> {
        Box::pin(async move {
            Ok(msgs
                .iter()
                .map(|m| {
                    tracing::info!(to = %m.to, title = %m.title, body = %m.body, "push (log driver)");
                    Ticket { ok: true, ..Ticket::default() }
                })
                .collect())
        })
    }
}
