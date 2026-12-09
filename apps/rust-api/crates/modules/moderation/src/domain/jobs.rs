//! Job names of the moderation module (`<module>.<job-kebab>`, ENG-102) and their payloads (ENG-483).

use serde::{Deserialize, Serialize};

/// `moderation.end-suspension`.
pub const END_SUSPENSION: &str = "moderation.end-suspension";

/// The payload of `moderation.end-suspension`: ids, not entities (ENG-483).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EndSuspensionPayload {
    pub user_id: String,
    pub action_id: String,
}

/// `moderation.sweep-suspension`: scheduled (`0 * * * *`, UTC), no payload.
pub const SWEEP_SUSPENSION: &str = "moderation.sweep-suspension";

/// `moderation.sweep-claims`: scheduled (`*/30 * * * *`, UTC), no payload; deletes expired claims.
pub const SWEEP_CLAIMS: &str = "moderation.sweep-claims";

/// The cron of [`SWEEP_CLAIMS`].
pub const SWEEP_CLAIMS_CRON: &str = "*/30 * * * *";
