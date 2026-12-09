//! Job names of the auth module (`<module>.<job-kebab>`, ENG-588) and their payloads (ENG-588).

use oxb_kernel_core::enums::Locale;
use serde::{Deserialize, Serialize};

/// `auth.otp-mail`: mails the code of an email challenge (ACC-11a).
pub const OTP_MAIL: &str = "auth.otp-mail";

/// The payload of `auth.otp-mail`: the challenge id and the language of the mail. The address is
/// the challenge's subject and the code waits in the cache beside the challenge, so neither sits in
/// the job store (ENG-588).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpMailPayload {
    pub challenge_id: String,
    pub locale: Locale,
}
