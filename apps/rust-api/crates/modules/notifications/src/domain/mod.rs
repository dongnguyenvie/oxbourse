//! Entities and rules of the notifications module (no IO): push tokens, limits, refusals, job
//! names and payloads.

pub mod campaign;
pub mod constants;
pub mod errors;
pub mod jobs;
pub mod push_token;

pub use push_token::{PushToken, is_expo_token, normalize_locale};
