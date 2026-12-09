//! SES events through SNS (MKT-20): the envelope and its mapping to provider events.

use serde::Deserialize;

use super::provider_event::ProviderEvent;

/// The SNS HTTP(S) envelope
/// (<https://docs.aws.amazon.com/sns/latest/dg/sns-message-and-json-formats.html>).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct SnsEnvelope {
    pub r#type: String,
    pub message_id: String,
    pub topic_arn: String,
    pub message: String,
    pub timestamp: String,
    pub signature: String,
    pub signature_version: String,
    #[serde(rename = "SigningCertURL")]
    pub signing_cert_url: String,
    pub subject: String,
    pub token: String,
    #[serde(rename = "SubscribeURL")]
    pub subscribe_url: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct Recipient {
    #[serde(rename = "emailAddress")]
    email_address: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct CommonHeaders {
    #[serde(rename = "messageId")]
    message_id: String,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SesMail {
    #[serde(rename = "commonHeaders")]
    common_headers: CommonHeaders,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SesBounce {
    #[serde(rename = "bounceType")]
    bounce_type: String,
    #[serde(rename = "bouncedRecipients")]
    bounced_recipients: Vec<Recipient>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SesComplaint {
    #[serde(rename = "complainedRecipients")]
    complained_recipients: Vec<Recipient>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct SesEvent {
    #[serde(rename = "notificationType")]
    notification_type: String,
    #[serde(rename = "eventType")]
    event_type: String,
    mail: SesMail,
    bounce: SesBounce,
    complaint: SesComplaint,
}

/// Maps a Notification to provider events: permanent bounces, complaints and opens; everything
/// else (transient bounce, delivery, send) maps to nothing.
pub fn sns_events(e: &SnsEnvelope) -> Vec<ProviderEvent> {
    let Ok(ses) = serde_json::from_str::<SesEvent>(&e.message) else {
        return Vec::new();
    };
    let kind = if ses.event_type.is_empty() {
        ses.notification_type.as_str()
    } else {
        ses.event_type.as_str()
    };
    let mut id = ses.mail.common_headers.message_id.trim().to_owned();
    if !id.is_empty() && !id.starts_with('<') {
        id = format!("<{id}>");
    }
    let event = |kind: &str, email: &str| ProviderEvent {
        kind: kind.to_owned(),
        email: email.to_owned(),
        message_id: id.clone(),
    };
    let addresses = |rs: &[Recipient]| -> Vec<String> {
        rs.iter()
            .map(|r| r.email_address.trim().to_owned())
            .filter(|a| !a.is_empty())
            .collect()
    };
    match kind {
        "Bounce" if ses.bounce.bounce_type == "Permanent" => {
            addresses(&ses.bounce.bounced_recipients)
                .iter()
                .map(|a| event("bounce", a))
                .collect()
        }
        "Complaint" => addresses(&ses.complaint.complained_recipients)
            .iter()
            .map(|a| event("complaint", a))
            .collect(),
        "Open" if !id.is_empty() => vec![event("open", "")],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn env(message: serde_json::Value) -> SnsEnvelope {
        SnsEnvelope {
            message: message.to_string(),
            ..SnsEnvelope::default()
        }
    }

    fn ev(kind: &str, email: &str, message_id: &str) -> ProviderEvent {
        ProviderEvent {
            kind: kind.into(),
            email: email.into(),
            message_id: message_id.into(),
        }
    }

    #[test]
    fn sns_events_mapping() {
        // a permanent bounce: one event per address, blanks dropped, the id wrapped in <>
        let bounce = env(json!({
            "notificationType": "Bounce",
            "mail": {"commonHeaders": {"messageId": "abc@mail"}},
            "bounce": {
                "bounceType": "Permanent",
                "bouncedRecipients": [
                    {"emailAddress": " a@x.dev "},
                    {"emailAddress": "  "},
                    {"emailAddress": "b@x.dev"}
                ]
            }
        }));
        assert_eq!(
            sns_events(&bounce),
            vec![
                ev("bounce", "a@x.dev", "<abc@mail>"),
                ev("bounce", "b@x.dev", "<abc@mail>")
            ]
        );

        // a complaint, with the id already wrapped
        let complaint = env(json!({
            "eventType": "Complaint",
            "mail": {"commonHeaders": {"messageId": "<m1>"}},
            "complaint": {"complainedRecipients": [{"emailAddress": "c@x.dev"}]}
        }));
        assert_eq!(
            sns_events(&complaint),
            vec![ev("complaint", "c@x.dev", "<m1>")]
        );

        // an open carries the message id only
        let open = env(json!({
            "eventType": "Open",
            "mail": {"commonHeaders": {"messageId": "m2"}}
        }));
        assert_eq!(sns_events(&open), vec![ev("open", "", "<m2>")]);

        // nothing worth a row: an open without an id, a transient bounce, a delivery, a send
        let open_no_id = env(json!({"eventType": "Open"}));
        let transient = env(json!({
            "notificationType": "Bounce",
            "bounce": {"bounceType": "Transient", "bouncedRecipients": [{"emailAddress": "a@x.dev"}]}
        }));
        for e in [
            open_no_id,
            transient,
            env(json!({"eventType": "Delivery"})),
            env(json!({"eventType": "Send"})),
        ] {
            assert!(sns_events(&e).is_empty(), "{e:?}");
        }

        // bad JSON
        let bad = SnsEnvelope {
            message: "{not json".into(),
            ..SnsEnvelope::default()
        };
        assert!(sns_events(&bad).is_empty());
    }
}
