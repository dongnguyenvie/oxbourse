//! The localized title and body of a push and its deep link (NTF-3, NTF-16, NTF-18).

use oxb_kernel_core::enums::NotificationType;

/// The title and body of a push.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PushText {
    pub title: String,
    pub body: String,
}

/// What a push text may mention.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PushTextInput {
    pub name: String,
    pub text: String,
    pub count: i64,
}

struct LocaleStrings {
    photo: &'static str,
    someone: &'static str,
    messages_body: fn(i64) -> String,
}

const EN: LocaleStrings = LocaleStrings {
    photo: "📷 Photo",
    someone: "Someone",
    messages_body: |c| format!("Sent {c} messages"),
};

const VI: LocaleStrings = LocaleStrings {
    photo: "📷 Ảnh",
    someone: "Ai đó",
    messages_body: |c| format!("Đã gửi {c} tin nhắn"),
};

/// `vi` or `en`.
pub fn normalize_locale(l: &str) -> &'static str {
    if l == "vi" { "vi" } else { "en" }
}

/// Builds the localized title and body (NTF-3: a count above 1 is the collapsed form).
pub fn push_text_for(t: NotificationType, locale: &str, input: &PushTextInput) -> PushText {
    let s = if normalize_locale(locale) == "vi" {
        &VI
    } else {
        &EN
    };
    let name = match input.name.trim() {
        "" => s.someone.to_owned(),
        n => n.to_owned(),
    };
    match t {
        NotificationType::NewMessage => {
            if input.count > 1 {
                return PushText {
                    title: name,
                    body: (s.messages_body)(input.count),
                };
            }
            let body = input.text.trim();
            PushText {
                title: name,
                body: if body.is_empty() {
                    s.photo.to_owned()
                } else {
                    body.to_owned()
                },
            }
        }
    }
}

/// The app target of a push (NTF-16, NTF-18).
pub fn deep_link(t: NotificationType, conversation_id: &str) -> String {
    const SCHEME: &str = "boilerplate://";
    match t {
        NotificationType::NewMessage => format!("{SCHEME}chats/{conversation_id}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(name: &str, text: &str, count: i64) -> PushTextInput {
        PushTextInput {
            name: name.into(),
            text: text.into(),
            count,
        }
    }

    #[test]
    fn push_text_cases() {
        let t = NotificationType::NewMessage;
        let en = push_text_for(t, "en", &input(" Ann ", " hi ", 1));
        assert_eq!((en.title.as_str(), en.body.as_str()), ("Ann", "hi"));
        let anon = push_text_for(t, "en", &input("  ", "", 1));
        assert_eq!(
            (anon.title.as_str(), anon.body.as_str()),
            ("Someone", "📷 Photo")
        );
        let vi = push_text_for(t, "vi", &input("", "", 1));
        assert_eq!((vi.title.as_str(), vi.body.as_str()), ("Ai đó", "📷 Ảnh"));
        let many = push_text_for(t, "vi", &input("An", "x", 3));
        assert_eq!(many.body, "Đã gửi 3 tin nhắn");
        let many_en = push_text_for(t, "fr", &input("An", "x", 2));
        assert_eq!(many_en.body, "Sent 2 messages");
        assert_eq!(deep_link(t, "c1"), "boilerplate://chats/c1");
    }
}
