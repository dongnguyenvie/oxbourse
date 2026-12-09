use std::collections::BTreeMap;

/// One email. An empty `from` uses the mailer's default sender (`MAIL_FROM`).
#[derive(Debug, Clone, Default)]
pub struct Message {
    /// From.
    pub from: String,
    /// To.
    pub to: Vec<String>,
    /// Reply to.
    pub reply_to: String,
    /// Subject.
    pub subject: String,
    /// Html.
    pub html: String,
    /// Text.
    pub text: String,
    /// Headers.
    pub headers: BTreeMap<String, String>,
}
