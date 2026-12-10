//! `oxb_infra_mailer`: the mailer trait with an SMTP driver (feature `smtp`, lettre) and a log
//! driver, plus the renderer of the templates exported by `pnpm --filter @repo/email export:rust`
//! (RB-1 Design).

#![deny(missing_docs)]
mod log;
mod message;
mod render;
#[cfg(feature = "smtp")]
mod smtp;

use std::future::Future;
use std::pin::Pin;

pub use log::LogMailer;
pub use message::Message;
pub use render::{Data, Rendered, Renderer, TemplatedMailer};
#[cfg(feature = "smtp")]
pub use smtp::{SmtpMailer, SmtpOptions};

/// Boxed future returned by the object-safe async traits of the infra crates.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Errors of the mailer component.
#[derive(Debug, thiserror::Error)]
pub enum MailError {
    /// The export folder holds no templates: run `pnpm --filter @repo/email export:rust`.
    #[error("mail templates not generated: run `pnpm --filter @repo/email export:rust`")]
    NotGenerated,
    /// Templates a module sends are not in the build: the boot refuses (ENG-601).
    #[error(
        "mail templates missing from the build: {}; run `pnpm --filter @repo/email export:rust` and rebuild",
        .0.join(", ")
    )]
    Missing(Vec<String>),
    /// No template has that name.
    #[error("unknown mail template: {0}")]
    UnknownTemplate(String),
    /// A template file could not be read.
    #[error("mail template file {file}: {source}")]
    TemplateFile {
        /// File.
        file: String,
        /// Source.
        #[source]
        source: std::io::Error,
    },
    /// The mail could not be built (bad address, ...).
    #[error("mail build: {0}")]
    Build(String),
    /// The transport refused or failed.
    #[error("mail send: {0}")]
    Send(String),
    /// The driver is refused by the environment (ENG-576).
    #[error("mailer driver `{0}` is refused in production")]
    RefusedInProduction(&'static str),
}

/// Sends messages.
pub trait Mailer: Send + Sync {
    /// Sends one message.
    fn send<'a>(&'a self, message: &'a Message) -> BoxFuture<'a, Result<(), MailError>>;
}

/// ENG-576: the log driver only logs, so production refuses it.
pub fn ensure_allowed(driver: &'static str, production: bool) -> Result<(), MailError> {
    if production && driver == "log" {
        return Err(MailError::RefusedInProduction(driver));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;

    use super::*;

    fn renderer() -> Renderer {
        Renderer::embedded()
    }

    fn manifest() -> serde_json::Value {
        let raw = render::EMBEDDED
            .iter()
            .find(|(p, _)| *p == "manifest.json")
            .map(|(_, body)| *body)
            .expect("templates exported before the build");
        serde_json::from_str(raw).unwrap()
    }

    /// Every combination of the dimensions of a template.
    fn combos(dims: &[String]) -> Vec<Data> {
        let mut out = vec![Data::new()];
        for d in dims {
            let values: Vec<Vec<(&str, serde_json::Value)>> = match d.as_str() {
                "locale" => vec![vec![("locale", json!("en"))], vec![("locale", json!("vi"))]],
                "audience" => vec![
                    vec![("audience", json!("member"))],
                    vec![("audience", json!("inbox"))],
                ],
                "cta" => vec![
                    vec![],
                    vec![
                        ("ctaLabel", json!("Go")),
                        ("ctaUrl", json!("https://x.test")),
                    ],
                ],
                "outcome" => vec![
                    vec![("outcome", json!("upheld"))],
                    vec![("outcome", json!("overturned"))],
                ],
                "alert" => vec![
                    vec![("alert", json!("deposit-reorged"))],
                    vec![("alert", json!("hot-wallet-over-limit"))],
                    vec![("alert", json!("chain-drift"))],
                ],
                "sanction" => vec![
                    vec![("sanction", json!("suspension"))],
                    vec![("sanction", json!("ban"))],
                ],
                other => panic!("unknown dim {other}"),
            };
            out = out
                .into_iter()
                .flat_map(|base| {
                    values.iter().map(move |v| {
                        let mut d = base.clone();
                        d.extend(v.iter().map(|(k, x)| ((*k).to_owned(), x.clone())));
                        d
                    })
                })
                .collect();
        }
        out
    }

    #[test]
    fn renders_exported_templates() {
        let r = renderer();
        let m = manifest();
        assert!(m.as_object().unwrap().len() >= 5);
        for (name, e) in m.as_object().unwrap() {
            assert!(r.has(name));
            let dims: Vec<String> = e["dims"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d.as_str().unwrap().to_owned())
                .collect();
            let keys: Vec<String> = e["keys"]
                .as_array()
                .unwrap()
                .iter()
                .map(|d| d.as_str().unwrap().to_owned())
                .collect();
            for base in combos(&dims) {
                // with every prop
                let mut full = base.clone();
                for k in &keys {
                    full.entry(k.clone())
                        .or_insert_with(|| json!(format!("VAL-{k}")));
                }
                let out = r
                    .render(name, &full)
                    .unwrap_or_else(|e| panic!("{name} {base:?}: {e}"));
                assert!(!out.subject.is_empty(), "{name} {base:?}");
                assert!(
                    !out.html.is_empty() && !out.text.is_empty(),
                    "{name} {base:?}"
                );
                for part in [&out.subject, &out.html, &out.text] {
                    assert!(!part.contains("{{"), "{name} {base:?}: placeholder left");
                }
                // without optional props: renders, nothing left unfilled
                let bare = r.render(name, &base).unwrap();
                assert!(
                    !bare.html.contains("{{") && !bare.text.contains("{{"),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn render_fills_and_escapes_values() {
        let r = renderer();
        let mut d = Data::new();
        d.insert("locale".into(), json!("vi"));
        d.insert("code".into(), json!("<b>12&34</b>"));
        d.insert("expiresInMinutes".into(), json!(10));
        let out = r.render("otp-code", &d).unwrap();
        assert!(out.html.contains("&lt;b&gt;12&amp;34&lt;/b&gt;"));
        assert!(!out.html.contains("<b>12"));
        assert!(out.html.contains("10"));
        // locale other than vi falls back to en
        d.insert("locale".into(), json!("fr"));
        let en = r.render("otp-code", &d).unwrap();
        d.insert("locale".into(), json!("en"));
        assert_eq!(en.subject, r.render("otp-code", &d).unwrap().subject);
        // a cta shows only with both label and url
        let mut c = Data::new();
        c.insert("ctaLabel".into(), json!("Open"));
        let no_cta = r.render("marketing-campaign", &c).unwrap();
        c.insert("ctaUrl".into(), json!("https://x.test/a"));
        let cta = r.render("marketing-campaign", &c).unwrap();
        assert!(!no_cta.html.contains("https://x.test/a"));
        assert!(cta.html.contains("https://x.test/a"));
    }

    #[test]
    fn missing_export_errors() {
        let dir = std::env::temp_dir().join(format!("oxb-mailer-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let empty = Renderer::new(&dir);
        assert!(matches!(
            empty.render("otp-code", &Data::new()),
            Err(MailError::NotGenerated)
        ));
        assert!(!empty.has("otp-code"));
        assert!(matches!(
            renderer().render("no-such-template", &Data::new()),
            Err(MailError::UnknownTemplate(n)) if n == "no-such-template"
        ));
        // a manifest entry whose files are gone
        std::fs::write(
            dir.join("manifest.json"),
            r#"{"x":{"dir":"x","dims":[],"keys":[]}}"#,
        )
        .unwrap();
        assert!(matches!(
            Renderer::new(&dir).render("x", &Data::new()),
            Err(MailError::TemplateFile { .. })
        ));
        // the boot check names what is missing
        assert!(matches!(
            Renderer::new(&dir).ensure(&["x"]),
            Err(MailError::Missing(m)) if m == ["x"]
        ));
        let err = empty.ensure(&["otp-code", "admin-invite"]).unwrap_err();
        assert!(matches!(&err, MailError::Missing(m) if m.len() == 2));
        assert!(err.to_string().contains("otp-code, admin-invite"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ENG-601: the processes render from the binary, not from the build machine's folder: a
    /// renderer works with the export folder gone.
    #[test]
    fn embedded_templates_need_no_folder() {
        let r = Renderer::embedded();
        let names: Vec<String> = manifest().as_object().unwrap().keys().cloned().collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        r.ensure(&names).unwrap();
        assert!(
            Renderer::new("/nonexistent/oxb-mail")
                .ensure(&["otp-code"])
                .is_err()
        );
        let mut d = Data::new();
        d.insert("code".into(), json!("654321"));
        assert!(r.render("otp-code", &d).unwrap().text.contains("654321"));
    }

    #[test]
    fn production_refuses_log_driver() {
        assert!(matches!(
            ensure_allowed("log", true),
            Err(MailError::RefusedInProduction("log"))
        ));
        assert!(ensure_allowed("log", false).is_ok());
        assert!(ensure_allowed("smtp", true).is_ok());
    }

    #[derive(Default)]
    struct Capture(Mutex<Vec<Message>>);
    impl Mailer for Capture {
        fn send<'a>(&'a self, m: &'a Message) -> BoxFuture<'a, Result<(), MailError>> {
            self.0.lock().unwrap().push(m.clone());
            Box::pin(async { Ok(()) })
        }
    }

    #[tokio::test]
    async fn templated_mailer_renders_and_sends() {
        let cap = Arc::new(Capture::default());
        let t = TemplatedMailer::new(renderer(), cap.clone());
        let mut d = Data::new();
        d.insert("code".into(), json!("123456"));
        t.send("otp-code", "a@b.test", &d).await.unwrap();
        {
            let sent = cap.0.lock().unwrap();
            assert_eq!(sent[0].to, vec!["a@b.test"]);
            assert!(sent[0].text.contains("123456"));
            assert!(sent[0].html.contains("123456"));
        }
        assert!(matches!(
            t.send("nope", "a@b.test", &Data::new()).await,
            Err(MailError::UnknownTemplate(_))
        ));
        assert!(LogMailer.send(&Message::default()).await.is_ok());
    }

    #[cfg(feature = "smtp")]
    mod smtp {
        use super::*;

        fn mailer() -> SmtpMailer {
            SmtpMailer::new(&SmtpOptions {
                host: "localhost".into(),
                port: 1025,
                user: String::new(),
                password: String::new(),
                secure: false,
                from: "Oxbourse <no-reply@example.test>".into(),
            })
            .unwrap()
        }

        fn wire(m: &Message) -> String {
            String::from_utf8(mailer().build(m).unwrap().formatted()).unwrap()
        }

        fn base() -> Message {
            Message {
                to: vec!["a@b.test".into(), "Bee <c@d.test>".into()],
                reply_to: "support@example.test".into(),
                subject: "Hello".into(),
                html: "<p>hi</p>".into(),
                text: "hi".into(),
                ..Message::default()
            }
        }

        #[test]
        fn smtp_builds_multipart_message() {
            let w = wire(&base());
            assert!(w.contains("From: Oxbourse <no-reply@example.test>"), "{w}");
            assert!(w.contains("To: a@b.test, Bee <c@d.test>"), "{w}");
            assert!(w.contains("Reply-To: support@example.test"), "{w}");
            assert!(w.contains("Subject: Hello"), "{w}");
            assert!(w.contains("multipart/alternative"), "{w}");
            assert!(w.contains("text/plain") && w.contains("text/html"), "{w}");
            assert!(w.contains("<p>hi</p>") && w.contains("\r\n\r\nhi"), "{w}");
            // an explicit from wins over the default sender
            let mut m = base();
            m.from = "Other <o@x.test>".into();
            assert!(wire(&m).contains("From: Other <o@x.test>"));
        }

        #[test]
        fn smtp_single_part_and_bad_addresses() {
            let mut m = base();
            m.text.clear();
            let w = wire(&m);
            assert!(w.contains("text/html") && !w.contains("multipart"), "{w}");
            let mut m = base();
            m.html.clear();
            let w = wire(&m);
            assert!(w.contains("text/plain") && !w.contains("multipart"), "{w}");
            let mut m = base();
            m.to = vec!["not an address".into()];
            assert!(matches!(mailer().build(&m), Err(MailError::Build(_))));
            let mut m = base();
            m.reply_to = "bad".into();
            assert!(matches!(mailer().build(&m), Err(MailError::Build(_))));
        }

        #[test]
        fn smtp_carries_custom_headers() {
            let mut m = base();
            m.headers
                .insert("List-Unsubscribe".into(), "<https://x.test/u>".into());
            assert!(wire(&m).contains("List-Unsubscribe: <https://x.test/u>"));
        }
    }
}
