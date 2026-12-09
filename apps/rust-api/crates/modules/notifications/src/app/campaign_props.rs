//! The template data of a campaign in one locale (MKT-7, MKT-10): the localized copy with
//! `{firstName}` filled in, and the unsubscribe page link.

use oxb_infra_mailer::Data;
use serde_json::Value;

use super::Marketing;
use crate::domain::campaign::Campaign;

/// Percent-encodes a query value (space as `+`).
pub(super) fn query_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(char::from(b));
            }
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// The data of the `marketing-campaign` template.
pub(super) fn campaign_props(
    cfg: &Marketing,
    c: &Campaign,
    locale: &str,
    first_name: &str,
    unsub_token: &str,
) -> Data {
    let vi = locale == "vi";
    let pick = |en: &str, vn: &str| (if vi { vn } else { en }).to_owned();
    let name = match first_name.trim() {
        "" if vi => "bạn",
        "" => "there",
        n => n,
    };
    let fill = |t: &str| t.replace("{firstName}", name);
    let subject = pick(&c.subject_en, &c.subject_vi);
    let preview = match pick(&c.preview_en, &c.preview_vi) {
        p if p.is_empty() => subject.clone(),
        p => p,
    };
    let opt = |v: &Option<String>| v.clone().unwrap_or_default();
    let prefix = if vi { "/vi" } else { "" };
    let mut d = Data::new();
    let mut put = |k: &str, v: String| {
        d.insert(k.to_owned(), Value::String(v));
    };
    put("locale", (if vi { "vi" } else { "en" }).to_owned());
    put("subject", fill(&subject));
    put("preview", fill(&preview));
    put(
        "body",
        fill(&pick(&c.body_en, &c.body_vi)).trim().to_owned(),
    );
    put(
        "ctaLabel",
        pick(&opt(&c.cta_label_en), &opt(&c.cta_label_vi)),
    );
    put("ctaUrl", opt(&c.cta_url));
    put(
        "unsubscribeUrl",
        format!(
            "{}{prefix}/unsubscribe?token={}",
            cfg.public_web_url.trim_end_matches('/'),
            query_escape(unsub_token)
        ),
    );
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::marketing;
    use chrono::Utc;
    use oxb_kernel_core::enums::{CampaignSegment, CampaignStatus};

    fn campaign() -> Campaign {
        let now = Utc::now();
        Campaign {
            id: "c1".into(),
            name: "Spring".into(),
            segment: CampaignSegment::AllOptedIn,
            status: CampaignStatus::Draft,
            subject_en: "Hi {firstName}".into(),
            subject_vi: "Chào {firstName}".into(),
            preview_en: String::new(),
            preview_vi: "Xem {firstName}".into(),
            body_en: "  Dear {firstName}\n".into(),
            body_vi: "Thân {firstName}".into(),
            cta_label_en: Some("Open".into()),
            cta_label_vi: Some("Mở".into()),
            cta_url: Some("https://app.test/x".into()),
            scheduled_at: None,
            started_at: None,
            finished_at: None,
            dispatch_job_id: None,
            recipient_count: 0,
            created_by_id: None,
            created_at: now,
            updated_at: now,
        }
    }

    fn text(d: &Data, k: &str) -> String {
        d[k].as_str().unwrap().to_owned()
    }

    #[test]
    fn campaign_props_rules() {
        let cfg = marketing();
        let c = campaign();

        // {firstName} is filled in subject and body; the body is trimmed
        let en = campaign_props(&cfg, &c, "en", "Ann", "tok");
        assert_eq!(text(&en, "locale"), "en");
        assert_eq!(text(&en, "subject"), "Hi Ann");
        assert_eq!(text(&en, "body"), "Dear Ann");
        assert_eq!(text(&en, "ctaLabel"), "Open");
        assert_eq!(text(&en, "ctaUrl"), "https://app.test/x");

        // a blank first name reads "there" in English and "bạn" in Vietnamese
        let blank = campaign_props(&cfg, &c, "en", "  ", "tok");
        assert_eq!(text(&blank, "subject"), "Hi there");
        let vi = campaign_props(&cfg, &c, "vi", "", "tok");
        assert_eq!(text(&vi, "subject"), "Chào bạn");
        assert_eq!(text(&vi, "ctaLabel"), "Mở");

        // the preview falls back to the (filled) subject when empty
        assert_eq!(text(&en, "preview"), "Hi Ann");
        assert_eq!(text(&vi, "preview"), "Xem bạn");

        // no call to action: empty strings
        let mut bare = campaign();
        bare.cta_label_en = None;
        bare.cta_url = None;
        let d = campaign_props(&cfg, &bare, "en", "Ann", "tok");
        assert_eq!(text(&d, "ctaLabel"), "");
        assert_eq!(text(&d, "ctaUrl"), "");

        // the unsubscribe link: /vi-prefixed for vi, the token query-escaped, no double slash
        assert_eq!(
            text(&en, "unsubscribeUrl"),
            "https://app.test/unsubscribe?token=tok"
        );
        let slash = Marketing {
            public_web_url: "https://app.test/".into(),
            ..cfg
        };
        let d = campaign_props(&slash, &c, "vi", "Ann", "a b+c/d=.é");
        assert_eq!(
            text(&d, "unsubscribeUrl"),
            "https://app.test/vi/unsubscribe?token=a+b%2Bc%2Fd%3D.%C3%A9"
        );
    }
}
