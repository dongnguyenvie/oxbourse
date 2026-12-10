//! Realtime on the booted app (RB-6.2; ENG-36, ENG-37, ENG-590): the socket accepts a member token
//! offered as a subprotocol and refuses a missing, malformed, expired or revoked one before the
//! upgrade; an event sent on one process reaches sockets on two API instances over Redis pubsub;
//! sign-out, sign-out-everywhere and account deletion close the sockets through the outbox
//! listeners (close code 4001).
//!
//! Needs `TEST_DATABASE_URL` (migrated Postgres) and `TEST_REDIS_URL`; skipped when either is
//! unset. One test function: two API instances run in this process on one Redis.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::process::Command;
use std::time::Duration;

use futures_util::StreamExt;
use oxb_app::{Role, Runtime, run};
use oxb_infra_realtime::Envelope;
use oxb_infra_security::{Claims, JwtProvider, TokenProvider};
use oxb_kernel_config::{Config, Vars};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::{self, Message};
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

type Client = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

const SESSION_ENDED: u16 = 4001;

fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn openssl(args: &[&str]) -> String {
    let out = Command::new("openssl").args(args).output().unwrap();
    assert!(out.status.success(), "openssl {args:?}");
    String::from_utf8(out.stdout).unwrap()
}

fn b64(s: &str) -> String {
    use std::process::Stdio;
    let mut c = Command::new("base64")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(s.as_bytes()).unwrap();
    let out = c.wait_with_output().unwrap();
    String::from_utf8(out.stdout).unwrap().replace('\n', "")
}

/// The RS256 pair (base64 PEMs), generated per run and shared by every instance.
fn keys() -> (String, String) {
    let dir = std::env::temp_dir().join(format!("rb-6-2-keys-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let key = dir.join("k.pem");
    let key_s = key.to_str().unwrap();
    openssl(&[
        "genpkey",
        "-algorithm",
        "RSA",
        "-pkeyopt",
        "rsa_keygen_bits:2048",
        "-out",
        key_s,
    ]);
    let public = openssl(&["pkey", "-in", key_s, "-pubout"]);
    let private = std::fs::read_to_string(&key).unwrap();
    std::fs::remove_dir_all(&dir).ok();
    (b64(&private), b64(&public))
}

fn config(port: u16, db: &str, redis: &str, prefix: &str, jwt: &(String, String)) -> Config {
    let port = port.to_string();
    let pairs = [
        ("PORT", port.as_str()),
        ("DATABASE_URL", db),
        ("SHUTDOWN_TIMEOUT_MS", "3000"),
        ("SHUTDOWN_DRAIN_MS", "50"),
        ("JWT_PRIVATE_KEY", jwt.0.as_str()),
        ("JWT_PUBLIC_KEY", jwt.1.as_str()),
        ("AUTH_OTP_SECRET", "rb-6-2-otp-secret-0123456789abcdef0"),
        ("AUTH_EMAIL_CODE_ENABLED", "true"),
        ("SMTP_HOST", ""),
        ("TRUST_PROXY_HOPS", "1"),
        ("CACHE_DRIVER", "redis"),
        ("PUBSUB_DRIVER", "redis"),
        ("QUEUE_DRIVER", "redis"),
        ("REDIS_URL", redis),
        ("REDIS_KEY_PREFIX", prefix),
    ];
    Config::from_vars(&Vars::from_pairs(pairs)).unwrap()
}

struct Resp {
    status: u16,
}

/// One plain HTTP/1.1 request with a bearer token.
async fn call(port: u16, method: &str, path: &str, token: &str) -> Resp {
    let (method, path, token) = (method.to_owned(), path.to_owned(), token.to_owned());
    tokio::task::spawn_blocking(move || {
        let mut s = TcpStream::connect(("127.0.0.1", port)).unwrap();
        s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
        static NEXT_IP: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let n = NEXT_IP.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        write!(
            s,
            "{method} {path} HTTP/1.1\r\nhost: localhost\r\nconnection: close\r\nx-forwarded-for: 10.2.{}.{}\r\nauthorization: Bearer {token}\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n{{}}",
            (n >> 8) & 255,
            n & 255
        )
        .unwrap();
        let mut raw = String::new();
        s.read_to_string(&mut raw).unwrap();
        Resp {
            status: raw.split(' ').nth(1).unwrap().parse().unwrap(),
        }
    })
    .await
    .unwrap()
}

/// A member with a session each for `devices`; returns the user id and one access token per
/// session.
async fn member(
    db: &oxb_kernel_db::Db,
    jwt: &JwtProvider,
    devices: usize,
) -> (String, Vec<(String, String)>) {
    let user = oxb_kernel_testkit::seed_user(db, &oxb_kernel_testkit::email("rt")).await;
    sqlx::query(
        "UPDATE users SET first_name = 'Rt', onboarding_completed_at = now() WHERE id = $1::uuid",
    )
    .bind(&user)
    .execute(db.pool())
    .await
    .unwrap();
    for doc in ["TERMS", "PRIVACY"] {
        sqlx::query(
            "INSERT INTO consents (id, user_id, document, version) VALUES ($1::uuid, $2::uuid, $3, '1')",
        )
        .bind(oxb_kernel_core::ids::new_string())
        .bind(&user)
        .bind(doc)
        .execute(db.pool())
        .await
        .unwrap();
    }
    let mut out = Vec::new();
    for _ in 0..devices {
        let hash = oxb_infra_security::sha256_hex(oxb_kernel_core::ids::new_string().as_bytes());
        let device = oxb_kernel_core::ids::new_string();
        let session =
            oxb_kernel_testkit::seed_session(db, &user, &device, &hash, chrono::Utc::now()).await;
        let token = mint(jwt, &user, &session, chrono::TimeDelta::minutes(10));
        out.push((session, token));
    }
    (user, out)
}

fn mint(jwt: &JwtProvider, user: &str, session: &str, ttl: chrono::TimeDelta) -> String {
    let mut claims = Claims::new(user, session, "member");
    claims.id = oxb_kernel_core::ids::new_string();
    claims.issued_at = Some(chrono::Utc::now());
    jwt.issue(claims, ttl).unwrap().value
}

/// Opens the socket the way a browser does: the token offered as a subprotocol.
async fn open(
    addr: SocketAddr,
    token: &str,
) -> Result<(Client, tungstenite::handshake::client::Response), tungstenite::Error> {
    let mut req = format!("ws://{addr}/v1/realtime")
        .into_client_request()
        .unwrap();
    req.headers_mut().insert(
        "sec-websocket-protocol",
        HeaderValue::from_str(&format!("oxb.realtime.v1, bearer.{token}")).unwrap(),
    );
    tokio_tungstenite::connect_async(req).await
}

fn refused(
    r: Result<(Client, tungstenite::handshake::client::Response), tungstenite::Error>,
) -> u16 {
    match r {
        Err(tungstenite::Error::Http(resp)) => resp.status().as_u16(),
        Err(e) => panic!("expected an HTTP refusal, got {e:?}"),
        Ok(_) => panic!("expected a refusal, the socket opened"),
    }
}

async fn next_text(ws: &mut Client) -> Value {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(10), ws.next())
            .await
            .expect("no frame within 10s")
            .expect("socket ended")
            .expect("read error");
        if let Message::Text(t) = msg {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

async fn silent(ws: &mut Client, ms: u64) -> bool {
    loop {
        match tokio::time::timeout(Duration::from_millis(ms), ws.next()).await {
            Err(_) => return true,
            Ok(Some(Ok(Message::Text(_)))) => return false,
            Ok(Some(Ok(_))) => {}
            Ok(_) => return false,
        }
    }
}

/// The close code the server sends, within 15 s.
async fn closed_with(ws: &mut Client) -> (u16, String) {
    loop {
        let msg = tokio::time::timeout(Duration::from_secs(15), ws.next())
            .await
            .expect("no close within 15s");
        match msg {
            Some(Ok(Message::Close(Some(f)))) => return (f.code.into(), f.reason.to_string()),
            Some(Ok(Message::Close(None))) => panic!("close without a code"),
            Some(Ok(_)) => {}
            other => panic!("socket ended without a close frame: {other:?}"),
        }
    }
}

async fn wait_up(port: u16) {
    for _ in 0..800 {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("api on {port} did not start");
}

#[tokio::test]
async fn realtime_flows_on_two_instances() {
    let (Ok(db_url), Ok(redis)) = (
        std::env::var("TEST_DATABASE_URL"),
        std::env::var("TEST_REDIS_URL"),
    ) else {
        eprintln!("TEST_DATABASE_URL or TEST_REDIS_URL is not set: skipped");
        return;
    };
    let db = oxb_kernel_testkit::db().expect("db");
    let jwt_keys = keys();
    let jwt = JwtProvider::new(&jwt_keys.0, &jwt_keys.1).unwrap();
    let prefix = format!("rb62-{}:", std::process::id());
    let (pa, pb) = (free_port(), free_port());
    let a = tokio::spawn(run(
        config(pa, &db_url, &redis, &prefix, &jwt_keys),
        Role::api(true),
    ));
    let b = tokio::spawn(run(
        config(pb, &db_url, &redis, &prefix, &jwt_keys),
        Role::api(true),
    ));
    wait_up(pa).await;
    wait_up(pb).await;
    let (aa, ab): (SocketAddr, SocketAddr) = (
        format!("127.0.0.1:{pa}").parse().unwrap(),
        format!("127.0.0.1:{pb}").parse().unwrap(),
    );
    // A third process only publishes: its hub sends through the same Redis pubsub.
    let publisher = Runtime::build(config(free_port(), &db_url, &redis, &prefix, &jwt_keys))
        .await
        .unwrap();

    // 1. A good token connects and the server selects `oxb.realtime.v1` (ENG-36).
    let (user, sessions) = member(&db, &jwt, 2).await;
    let (s1, t1) = &sessions[0];
    let (s2, t2) = &sessions[1];
    let (mut w1, resp) = open(aa, t1).await.expect("good token connects");
    assert_eq!(resp.status().as_u16(), 101);
    assert_eq!(
        resp.headers()["sec-websocket-protocol"],
        "oxb.realtime.v1",
        "the subprotocol is echoed, never the token"
    );

    // 2. No token opens an anonymous socket (public market streams only). A token that is
    // malformed, expired or revoked is refused before the upgrade, never made anonymous.
    let (_anonymous, resp) = tokio_tungstenite::connect_async(format!("ws://{aa}/v1/realtime"))
        .await
        .expect("no token connects anonymously");
    assert_eq!(resp.status().as_u16(), 101);
    assert_eq!(refused(open(aa, "not-a-jwt").await), 401, "malformed token");
    let expired = mint(&jwt, &user, s1, chrono::TimeDelta::seconds(-120));
    assert_eq!(refused(open(aa, &expired).await), 401, "expired token");
    let gone = mint(
        &jwt,
        &user,
        &oxb_kernel_core::ids::new_string(),
        chrono::TimeDelta::minutes(5),
    );
    assert_eq!(refused(open(aa, &gone).await), 401, "unknown session");

    // 3. Fan-out: a second socket of the member on the other instance, another member's socket on
    // the first; an event sent by a third process reaches both of the member's, nobody else.
    let (mut w2, _) = open(ab, t2).await.expect("second instance connects");
    let (other, other_sessions) = member(&db, &jwt, 1).await;
    let (mut wo, _) = open(aa, &other_sessions[0].1).await.unwrap();
    let frame = Envelope::new("balanceChanged", &json!({ "accountId": "c1", "n": 1 })).unwrap();
    publisher
        .deps
        .realtime
        .send_to_user(&user, &frame)
        .await
        .unwrap();
    for ws in [&mut w1, &mut w2] {
        let got = next_text(ws).await;
        assert_eq!(got["type"], "balanceChanged");
        assert_eq!(got["data"]["accountId"], "c1");
    }
    assert!(silent(&mut wo, 400).await, "another member gets nothing");

    // 4. Sign out one session: only that socket closes (auth.signedOut listener), the other
    // instance's socket stays open and still receives events.
    assert_eq!(call(pa, "POST", "/v1/auth/sign-out", t1).await.status, 200);
    let (code, _) = closed_with(&mut w1).await;
    assert_eq!(code, SESSION_ENDED, "signed-out session closes with 4001");
    let frame = Envelope::new("balanceChanged", &json!({ "accountId": "c1", "n": 2 })).unwrap();
    publisher
        .deps
        .realtime
        .send_to_user(&user, &frame)
        .await
        .unwrap();
    assert_eq!(next_text(&mut w2).await["data"]["n"], 2);
    // The revoked session cannot reconnect.
    assert_eq!(refused(open(aa, t1).await), 401, "revoked token");

    // 5. Sign out everywhere closes the rest, on whichever instance holds the socket.
    let _ = s2;
    assert_eq!(
        call(pb, "POST", "/v1/auth/sign-out-everywhere", t2)
            .await
            .status,
        200
    );
    assert_eq!(closed_with(&mut w2).await.0, SESSION_ENDED);

    // 6. Account deletion closes the member's sockets (users.deleted listener).
    let (_, victim) = member(&db, &jwt, 1).await;
    let (mut wv, _) = open(ab, &victim[0].1).await.unwrap();
    let r = call(pa, "POST", "/v1/me/deletion", &victim[0].1).await;
    assert_eq!(r.status, 200, "deletion accepted");
    assert_eq!(closed_with(&mut wv).await.0, SESSION_ENDED);

    // The unaffected member's socket is still open and live.
    let frame = Envelope::new("balanceChanged", &json!({ "n": 3 })).unwrap();
    publisher
        .deps
        .realtime
        .send_to_user(&other, &frame)
        .await
        .unwrap();
    assert_eq!(next_text(&mut wo).await["data"]["n"], 3);

    a.abort();
    b.abort();
}
