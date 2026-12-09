//! Expo push service sender: chunks of 100 messages, receipts in chunks of 1000 ids,
//! `EXPO_ACCESS_TOKEN` optional.

use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{BoxFuture, Message, PushError, Receipt, Sender, Ticket};

const ENDPOINT: &str = "https://exp.host/--/api/v2/push/send";
const RECEIPTS_ENDPOINT: &str = "https://exp.host/--/api/v2/push/getReceipts";
const CHUNK_SIZE: usize = 100;
const RECEIPT_CHUNK: usize = 1000;
const MAX_BODY: usize = 1 << 20;

/// Posts to the Expo push API.
#[derive(Debug, Clone)]
pub struct ExpoSender {
    token: String,
    client: reqwest::Client,
    url: String,
    receipts_url: String,
}

impl ExpoSender {
    /// Builds a sender; `token` may be empty (no `Authorization` header).
    pub fn new(token: &str) -> Result<Self, PushError> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| PushError::Config(format!("expo client: {e}")))?;
        Ok(Self {
            token: token.to_owned(),
            client,
            url: ENDPOINT.to_owned(),
            receipts_url: RECEIPTS_ENDPOINT.to_owned(),
        })
    }

    /// Points the sender at a mock server (tests).
    #[cfg(test)]
    pub(crate) fn with_base(mut self, base: &str) -> Self {
        self.url = format!("{base}/send");
        self.receipts_url = format!("{base}/receipts");
        self
    }

    async fn post(&self, url: &str, payload: &impl Serialize) -> Result<Vec<u8>, PushError> {
        let mut req = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json")
            .json(payload);
        if !self.token.is_empty() {
            req = req.bearer_auth(&self.token);
        }
        let mut res = req
            .send()
            .await
            .map_err(|e| PushError::Send(format!("expo: {e}")))?;
        let status = res.status();
        let mut raw = Vec::new();
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|e| PushError::Send(format!("expo: read: {e}")))?
        {
            raw.extend_from_slice(&chunk);
            if raw.len() >= MAX_BODY {
                raw.truncate(MAX_BODY);
                break;
            }
        }
        if !status.is_success() {
            return Err(PushError::Send(format!(
                "expo: status {}: {}",
                status.as_u16(),
                String::from_utf8_lossy(&raw)
            )));
        }
        Ok(raw)
    }

    async fn send_chunk(&self, msgs: &[Message]) -> Result<Vec<Ticket>, PushError> {
        let body: Vec<WireMessage<'_>> = msgs.iter().map(WireMessage::from).collect();
        let raw = self.post(&self.url, &body).await?;
        let parsed: DataList = serde_json::from_slice(&raw)
            .map_err(|e| PushError::Send(format!("expo: decode: {e}")))?;
        Ok(parsed
            .data
            .into_iter()
            .map(|t| Ticket {
                ok: t.status == "ok",
                id: t.id,
                error: t.details.error,
                message: t.message,
            })
            .collect())
    }
}

impl Sender for ExpoSender {
    fn send<'a>(&'a self, msgs: &'a [Message]) -> BoxFuture<'a, Result<Vec<Ticket>, PushError>> {
        Box::pin(async move {
            let mut out = Vec::with_capacity(msgs.len());
            for chunk in msgs.chunks(CHUNK_SIZE) {
                out.extend(self.send_chunk(chunk).await?);
            }
            Ok(out)
        })
    }

    fn receipts<'a>(
        &'a self,
        ids: &'a [String],
    ) -> BoxFuture<'a, Result<HashMap<String, Receipt>, PushError>> {
        Box::pin(async move {
            let mut out = HashMap::with_capacity(ids.len());
            for chunk in ids.chunks(RECEIPT_CHUNK) {
                let raw = self
                    .post(&self.receipts_url, &serde_json::json!({ "ids": chunk }))
                    .await?;
                let parsed: DataMap = serde_json::from_slice(&raw)
                    .map_err(|e| PushError::Send(format!("expo: decode: {e}")))?;
                for (id, t) in parsed.data {
                    out.insert(
                        id,
                        Receipt {
                            ok: t.status == "ok",
                            error: t.details.error,
                            message: t.message,
                        },
                    );
                }
            }
            Ok(out)
        })
    }
}

/// The Expo request shape; empty fields are left out.
#[derive(Serialize)]
struct WireMessage<'a> {
    to: &'a str,
    title: &'a str,
    body: &'a str,
    #[serde(skip_serializing_if = "Map::is_empty")]
    data: &'a Map<String, Value>,
    #[serde(skip_serializing_if = "str::is_empty")]
    sound: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    badge: Option<u32>,
    #[serde(rename = "channelId", skip_serializing_if = "str::is_empty")]
    channel_id: &'a str,
    #[serde(skip_serializing_if = "str::is_empty")]
    priority: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    ttl: Option<u32>,
    #[serde(rename = "collapseId", skip_serializing_if = "str::is_empty")]
    collapse_id: &'a str,
}

impl<'a> From<&'a Message> for WireMessage<'a> {
    fn from(m: &'a Message) -> Self {
        Self {
            to: &m.to,
            title: &m.title,
            body: &m.body,
            data: &m.data,
            sound: &m.sound,
            badge: m.badge,
            channel_id: &m.channel_id,
            priority: &m.priority,
            ttl: m.ttl,
            collapse_id: &m.collapse_id,
        }
    }
}

#[derive(Deserialize, Default)]
struct WireTicket {
    #[serde(default)]
    status: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    message: String,
    #[serde(default)]
    details: WireDetails,
}

#[derive(Deserialize, Default)]
struct WireDetails {
    #[serde(default)]
    error: String,
}

#[derive(Deserialize)]
struct DataList {
    #[serde(default)]
    data: Vec<WireTicket>,
}

#[derive(Deserialize)]
struct DataMap {
    #[serde(default)]
    data: HashMap<String, WireTicket>,
}
