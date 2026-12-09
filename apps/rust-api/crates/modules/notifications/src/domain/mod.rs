//! Entities and rules of the notifications module (no IO): push tokens, the per-type toggles, the
//! localized push text, limits, refusals, job names and payloads.

pub mod campaign;
pub mod constants;
pub mod errors;
pub mod jobs;
pub mod preferences;
pub mod push_text;
pub mod push_token;

pub use preferences::Preferences;
pub use push_text::{PushText, PushTextInput, deep_link, normalize_locale, push_text_for};
pub use push_token::{PushToken, is_expo_token};
