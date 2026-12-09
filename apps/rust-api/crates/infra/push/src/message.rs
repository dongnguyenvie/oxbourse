use serde_json::{Map, Value};

/// One notification to one device token.
#[derive(Debug, Clone, Default)]
pub struct Message {
    /// To.
    pub to: String,
    /// Title.
    pub title: String,
    /// Body.
    pub body: String,
    /// Data.
    pub data: Map<String, Value>,
    /// Sound.
    pub sound: String,
    /// Badge.
    pub badge: Option<u32>,
    /// The Android notification channel.
    pub channel_id: String,
    /// `default`, `normal` or `high`.
    pub priority: String,
    /// How long the provider keeps the message for an offline device, in seconds.
    pub ttl: Option<u32>,
    /// Replaces an earlier undelivered message with the same id.
    pub collapse_id: String,
}

/// The provider's delivery outcome for one ticket id.
#[derive(Debug, Clone, Default)]
pub struct Receipt {
    /// Ok.
    pub ok: bool,
    /// Error.
    pub error: String,
    /// Message.
    pub message: String,
}

/// The provider's answer for one message, in the order sent.
#[derive(Debug, Clone, Default)]
pub struct Ticket {
    /// Ok.
    pub ok: bool,
    /// Id.
    pub id: String,
    /// The provider code, e.g. `DeviceNotRegistered` (the token must be disabled, NTF-10).
    pub error: String,
    /// Message.
    pub message: String,
}
