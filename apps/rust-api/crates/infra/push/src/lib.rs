//! `oxb_infra_push`: push sender trait with an Expo driver (feature `expo`, reqwest) and a log
//! driver for offline runs and tests. Building a request sends nothing.

#![deny(missing_docs)]
#[cfg(feature = "expo")]
mod expo;
mod log;
mod message;

use std::future::Future;
use std::pin::Pin;

#[cfg(feature = "expo")]
pub use expo::ExpoSender;
pub use log::LogSender;
pub use message::{Message, Receipt, Ticket};

/// Boxed future returned by the object-safe async traits of the infra crates.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// The ticket error of a dead token (the token must be disabled, NTF-10).
pub const ERROR_DEVICE_NOT_REGISTERED: &str = "DeviceNotRegistered";

/// Errors of the push component.
#[derive(Debug, thiserror::Error)]
pub enum PushError {
    /// The driver is not configured or its credentials are unusable.
    #[error("push config: {0}")]
    Config(String),
    /// The whole call failed (transport, auth); per-message failures are tickets.
    #[error("push send: {0}")]
    Send(String),
    /// The driver is refused by the environment (ENG-576).
    #[error("push driver `{0}` is refused in production")]
    RefusedInProduction(&'static str),
}

/// Delivers messages.
pub trait Sender: Send + Sync {
    /// Sends the messages; the tickets come back in the order sent.
    fn send<'a>(&'a self, msgs: &'a [Message]) -> BoxFuture<'a, Result<Vec<Ticket>, PushError>>;

    /// Fetches the delivery receipts of ticket ids; drivers without receipts return none.
    fn receipts<'a>(
        &'a self,
        _ids: &'a [String],
    ) -> BoxFuture<'a, Result<std::collections::HashMap<String, Receipt>, PushError>> {
        Box::pin(async { Ok(std::collections::HashMap::new()) })
    }
}

#[cfg(all(test, feature = "expo"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::extract::State;
    use axum::http::HeaderMap;
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::{Value, json};

    use super::*;

    type Seen = Arc<Mutex<Vec<(Option<String>, Value)>>>;
    type Reply = fn(&Value, bool) -> Value;

    /// A mock Expo server: records (authorization, body); `reply` makes the response from a body.
    async fn mock(reply: fn(&Value, bool) -> Value) -> (String, Seen) {
        let seen: Seen = Arc::default();
        async fn send(
            State((seen, reply)): State<(Seen, Reply)>,
            h: HeaderMap,
            Json(b): Json<Value>,
        ) -> Json<Value> {
            seen.lock().unwrap().push((auth(&h), b.clone()));
            Json(reply(&b, false))
        }
        async fn receipts(
            State((seen, reply)): State<(Seen, Reply)>,
            h: HeaderMap,
            Json(b): Json<Value>,
        ) -> Json<Value> {
            seen.lock().unwrap().push((auth(&h), b.clone()));
            Json(reply(&b, true))
        }
        fn auth(h: &HeaderMap) -> Option<String> {
            h.get("authorization")
                .map(|v| v.to_str().unwrap().to_owned())
        }
        let app = Router::new()
            .route("/send", post(send))
            .route("/receipts", post(receipts))
            .with_state((seen.clone(), reply));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        (base, seen)
    }

    fn ok_all(b: &Value, receipts: bool) -> Value {
        if receipts {
            let m: serde_json::Map<String, Value> = b["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| (i.as_str().unwrap().to_owned(), json!({"status": "ok"})))
                .collect();
            json!({ "data": m })
        } else {
            let t: Vec<Value> = b
                .as_array()
                .unwrap()
                .iter()
                .map(|_| json!({"status": "ok", "id": "tid"}))
                .collect();
            json!({ "data": t })
        }
    }

    fn msg(to: &str) -> Message {
        Message {
            to: to.into(),
            title: "t".into(),
            body: "b".into(),
            ..Message::default()
        }
    }

    #[tokio::test]
    async fn expo_builds_send_request() {
        let (base, seen) = mock(ok_all).await;
        // no token: no Authorization header; empty fields are omitted
        let s = ExpoSender::new("").unwrap().with_base(&base);
        s.send(&[msg("ExponentPushToken[a]")]).await.unwrap();
        {
            let g = seen.lock().unwrap();
            assert_eq!(g[0].0, None);
            assert_eq!(
                g[0].1,
                json!([{"to": "ExponentPushToken[a]", "title": "t", "body": "b"}])
            );
        }
        // token set: bearer; every optional field is named as Expo wants
        seen.lock().unwrap().clear();
        let s = ExpoSender::new("secret").unwrap().with_base(&base);
        let full = Message {
            data: json!({"k": 1}).as_object().unwrap().clone(),
            sound: "default".into(),
            badge: Some(3),
            channel_id: "chat".into(),
            priority: "high".into(),
            ttl: Some(60),
            collapse_id: "c1".into(),
            ..msg("T")
        };
        s.send(&[full]).await.unwrap();
        {
            let g = seen.lock().unwrap();
            assert_eq!(g[0].0.as_deref(), Some("Bearer secret"));
            assert_eq!(
                g[0].1,
                json!([{"to": "T", "title": "t", "body": "b", "data": {"k": 1}, "sound": "default",
                    "badge": 3, "channelId": "chat", "priority": "high", "ttl": 60,
                    "collapseId": "c1"}])
            );
        }
        // chunks of 100, tickets in the order sent
        seen.lock().unwrap().clear();
        let msgs: Vec<Message> = (0..250).map(|i| msg(&format!("T{i}"))).collect();
        let tickets = s.send(&msgs).await.unwrap();
        assert_eq!(tickets.len(), 250);
        let sizes: Vec<usize> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|(_, b)| b.as_array().unwrap().len())
            .collect();
        assert_eq!(sizes, vec![100, 100, 50]);
        // empty input sends nothing
        seen.lock().unwrap().clear();
        assert!(s.send(&[]).await.unwrap().is_empty());
        assert!(seen.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn expo_maps_tickets() {
        let (base, _) = mock(|_, _| {
            json!({"data": [
                {"status": "ok", "id": "abc"},
                {"status": "error", "message": "gone", "details": {"error": "DeviceNotRegistered"}},
                {"status": "error", "message": "boom"}
            ]})
        })
        .await;
        let s = ExpoSender::new("").unwrap().with_base(&base);
        let t = s.send(&[msg("a"), msg("b"), msg("c")]).await.unwrap();
        assert!(t[0].ok);
        assert_eq!(t[0].id, "abc");
        assert!(!t[1].ok);
        assert_eq!(t[1].error, ERROR_DEVICE_NOT_REGISTERED);
        assert_eq!(t[1].message, "gone");
        assert!(!t[2].ok);
        assert_eq!(t[2].error, "");
        assert_eq!(t[2].message, "boom");
    }

    #[tokio::test]
    async fn expo_non_success_status_is_an_error() {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let app = Router::new().route(
            "/send",
            post(|| async { (axum::http::StatusCode::UNAUTHORIZED, "nope") }),
        );
        tokio::spawn(async move { axum::serve(l, app).await.unwrap() });
        let s = ExpoSender::new("").unwrap().with_base(&base);
        let e = s.send(&[msg("a")]).await.unwrap_err();
        assert!(matches!(e, PushError::Send(ref m) if m.contains("401") && m.contains("nope")));
    }

    #[tokio::test]
    async fn expo_maps_receipts() {
        let (base, seen) = mock(|b, r| {
            if !r {
                return ok_all(b, false);
            }
            let m: serde_json::Map<String, Value> = b["ids"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| {
                    let id = i.as_str().unwrap();
                    let v = if id == "bad" {
                        json!({"status": "error", "message": "x", "details": {"error": "DeviceNotRegistered"}})
                    } else {
                        json!({"status": "ok"})
                    };
                    (id.to_owned(), v)
                })
                .collect();
            json!({ "data": m })
        })
        .await;
        let s = ExpoSender::new("").unwrap().with_base(&base);
        let mut ids: Vec<String> = (0..2500).map(|i| format!("id{i}")).collect();
        ids.push("bad".into());
        let r = s.receipts(&ids).await.unwrap();
        assert_eq!(r.len(), 2501);
        assert!(r["id0"].ok);
        assert!(!r["bad"].ok);
        assert_eq!(r["bad"].error, ERROR_DEVICE_NOT_REGISTERED);
        assert_eq!(r["bad"].message, "x");
        let sizes: Vec<usize> = seen
            .lock()
            .unwrap()
            .iter()
            .map(|(_, b)| b["ids"].as_array().unwrap().len())
            .collect();
        assert_eq!(sizes, vec![1000, 1000, 501]);
    }

    #[tokio::test]
    async fn log_sender_has_no_receipts() {
        assert!(LogSender.receipts(&["x".into()]).await.unwrap().is_empty());
    }
}
