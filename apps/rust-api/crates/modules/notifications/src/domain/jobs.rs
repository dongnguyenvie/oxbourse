//! Job names of the notifications module (`<module>.<job-kebab>`, ENG-102) and their payloads.

use oxb_kernel_core::enums::NotificationType;
use serde::{Deserialize, Serialize};

/// `notifications.push`: one queued notification (5 attempts, 10 s backoff).
pub const PUSH: &str = "notifications.push";

/// `notifications.receipts`: the Expo tickets to check.
pub const RECEIPTS: &str = "notifications.receipts";

/// `notifications.purge-stale-tokens`: scheduled daily, no payload.
pub const PURGE_STALE_TOKENS: &str = "notifications.purge-stale-tokens";

/// The schedule of the daily purge and its spec (UTC).
pub const SCHEDULE_STALE_PURGE: &str = "notifications-purge-stale-tokens";
pub const CRON_PURGE_STALE: &str = "30 3 * * *";

/// Attempts and backoff of `notifications.push`.
pub const PUSH_ATTEMPTS: u32 = 5;
pub const PUSH_BACKOFF: std::time::Duration = std::time::Duration::from_secs(10);

/// The payload of `notifications.push`. Whether it is still wanted is decided when it runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PushPayload {
    #[serde(rename = "type")]
    pub kind: NotificationType,
    pub recipient_id: String,
    pub actor_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub conversation_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

/// The payload of `notifications.receipts`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReceiptsPayload {
    pub tickets: Vec<TicketRef>,
}

/// One accepted push: the Expo ticket and the token it went to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TicketRef {
    pub id: String,
    pub token: String,
}

/// `marketing.dispatch`: creates the deliveries of a campaign and queues their sends (MKT-12).
pub const DISPATCH: &str = "marketing.dispatch";

/// `marketing.send`: the send of one marketing email.
pub const SEND: &str = "marketing.send";

/// Retry budget of `marketing.send`; the last attempt marks the delivery FAILED.
pub const SEND_ATTEMPTS: u32 = 5;

/// A dispatch scans the whole audience, so it may run long.
pub const DISPATCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(3600);

/// The payload of `marketing.dispatch`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DispatchPayload {
    pub campaign_id: String,
}

/// The payload of `marketing.send`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendPayload {
    pub delivery_id: String,
}

/// How long after the dispatch the n-th send of a campaign is due: the sends are spread through
/// the queue, `SENDS_PER_SECOND` apart (MKT-12), so any number of workers keeps the rate.
pub fn send_delay(n: usize) -> std::time::Duration {
    let ms = (n as u64).saturating_mul(1000) / u64::from(super::constants::SENDS_PER_SECOND);
    std::time::Duration::from_millis(ms)
}
