//! Job names of the support module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// `support.mail`.
pub const MAIL: &str = "support.mail";

/// The payload of `support.mail`: one mail by template id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MailPayload {
    pub template: String,
    pub to: String,
    pub data: BTreeMap<String, Value>,
}
