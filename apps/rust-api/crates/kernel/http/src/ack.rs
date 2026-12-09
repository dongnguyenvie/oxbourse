//! The plain `{ ok }` acknowledgement several modules answer: one schema, so the contract names it
//! once.

use serde::Serialize;
use utoipa::ToSchema;

// A plain acknowledgement.
/// Ok output body.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub struct OkResponse {
    ok: bool,
}

impl OkResponse {
    /// Creates a new instance.
    pub fn new(ok: bool) -> Self {
        Self { ok }
    }
}

// The `{ ok }` acknowledgement named `OKResponse` (push tokens, marketing unsubscribe, campaign
// test send): a second schema beside `OkResponse`, kept so the contract matches.
/// Ok ack output body.
#[derive(Debug, Serialize, ToSchema)]
#[serde(deny_unknown_fields)]
#[schema(as = OkAckResponse)]
pub struct OkAckResponse {
    ok: bool,
}

impl OkAckResponse {
    /// Creates a new instance.
    pub fn new(ok: bool) -> Self {
        Self { ok }
    }
}
