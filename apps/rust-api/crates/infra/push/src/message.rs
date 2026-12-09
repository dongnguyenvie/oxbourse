use serde_json::{Map, Value};

/// One notification to one device token.
#[derive(Debug, Clone, Default)]
pub struct Message {
    pub to: String,
    pub title: String,
    pub body: String,
    pub data: Map<String, Value>,
    pub sound: String,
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
    pub ok: bool,
    pub error: String,
    pub message: String,
}

/// The provider's answer for one message, in the order sent.
#[derive(Debug, Clone, Default)]
pub struct Ticket {
    pub ok: bool,
    pub id: String,
    /// The provider code, e.g. `DeviceNotRegistered` (the token must be disabled, NTF-10).
    pub error: String,
    pub message: String,
}
