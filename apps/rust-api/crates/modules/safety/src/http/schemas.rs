//! DTOs shared by the operations of the module.

use oxb_kernel_core::FieldError;
use serde::Serialize;
use utoipa::ToSchema;

// The body of `blockUser` and `reportUser`.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = SafetyOKOutput)]
#[serde(deny_unknown_fields)]
pub struct SafetyOkOutputBody {
    ok: bool,
}

impl SafetyOkOutputBody {
    pub fn new() -> Self {
        Self { ok: true }
    }
}

/// The uuid check of a body field.
pub fn uuid_error(location: &str) -> FieldError {
    FieldError::new(location, "expected string to be RFC 9562 UUID")
}
