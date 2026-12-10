//! `oxb_mod_auth_port`: what other modules may use of the auth module: event topics and payloads,
//! and the DTOs of sign-in and sessions (ENG-583). A consumer never depends on `oxb_mod_auth`; it
//! declares the trait it needs in its own crate and `oxb_app` adapts the provider of `oxb_mod_auth`
//! to it.

#![deny(missing_docs)]
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Topic `auth.signedUp`: a first sign-in that created the account (analytics `signed_up`).
pub const SIGNED_UP: &str = "auth.signedUp";

/// The payload of `auth.signedUp`: ids, not entities (ENG-588). Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedUp {
    /// User id.
    pub user_id: String,
    /// Method.
    pub method: String,
}

/// Topic `auth.signedOut`: one device signed out or revoked by its owner.
pub const SIGNED_OUT: &str = "auth.signedOut";

/// The payload of `auth.signedOut`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedOut {
    /// User id.
    pub user_id: String,
    /// Device id.
    pub device_id: String,
    /// The session that ended; the realtime hub closes only its sockets (ENG-37).
    pub session_id: String,
}

/// Topic `auth.signedOutEverywhere`: sign out everywhere.
pub const SIGNED_OUT_EVERYWHERE: &str = "auth.signedOutEverywhere";

/// The payload of `auth.signedOutEverywhere`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SignedOutEverywhere {
    /// User id.
    pub user_id: String,
}

/// Topic `auth.passwordChanged`: a member set, changed or lost their password (ACC-204), the
/// security trail of the password lifecycle.
pub const PASSWORD_CHANGED: &str = "auth.passwordChanged";

/// The payload of `auth.passwordChanged`. Delivery is at least once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordChanged {
    /// User id.
    pub user_id: String,
    /// `SET` (first password, sign-up included), `CHANGED` or `REMOVED` (a code sign-in proved
    /// the inbox of an unverified account, ACC-203).
    pub change: String,
}

/// The device a session belongs to. `platform` is a `DevicePlatform` string, checked by the
/// operation that reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceInput {
    /// Device id.
    pub device_id: String,
    /// Platform.
    pub platform: String,
    /// Device name.
    pub device_name: Option<String>,
    /// App version.
    pub app_version: Option<String>,
}

/// Who sent the request: session rows, consent rows, rate limits.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ClientMeta {
    /// Ip.
    pub ip: String,
    /// User agent.
    pub user_agent: String,
}

/// The member of a session payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthUser {
    /// Id.
    pub id: String,
    /// Email.
    pub email: Option<String>,
    /// Name.
    pub name: Option<String>,
    /// Status.
    pub status: String,
}

/// A new or refreshed session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthPayload {
    /// Access token.
    pub access_token: String,
    /// Refresh token.
    pub refresh_token: String,
    /// Access token expires at.
    pub access_token_expires_at: DateTime<Utc>,
    /// User.
    pub user: AuthUser,
    /// Is new user.
    pub is_new_user: bool,
    /// Needs consent.
    pub needs_consent: bool,
}

/// The identity values checked against the ban list (ACC-70).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BanListQuery {
    /// Canonical (ACC-73), or empty.
    pub email: String,
    /// `google:<sub>`, or empty.
    pub subject: String,
}

/// What an `ACCOUNT_BANNED` / `ACCOUNT_SUSPENDED` refusal carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppealOffer {
    /// `NONE`, `PENDING`, `UPHELD`, `OVERTURNED` or `UNAVAILABLE`.
    pub appeal_status: String,
    /// The sanction's reason key; `None` when no member action is behind the refusal.
    pub reason_category: Option<String>,
    /// Single-use, 30 min; only with `appeal_status` `NONE`.
    pub appeal_token: Option<String>,
}

/// A checked Google token (ACC-13).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VerifiedIdentity {
    /// Subject.
    pub subject: String,
    /// Lower-cased and trimmed; `None` when the token carries none.
    pub email: Option<String>,
    /// Email verified.
    pub email_verified: bool,
    /// Name.
    pub name: Option<String>,
}

/// An issued code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtpChallenge {
    /// Challenge id.
    pub challenge_id: String,
    /// Resend available at.
    pub resend_available_at: DateTime<Utc>,
}

/// One sign-in method of a member as the users module reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserIdentity {
    /// Id.
    pub id: String,
    /// User id.
    pub user_id: String,
    /// An `AuthProvider` string.
    pub provider: String,
    /// Provider user id.
    pub provider_user_id: String,
    /// Email.
    pub email: Option<String>,
    /// Email verified.
    pub email_verified: bool,
    /// Refresh token enc.
    pub refresh_token_enc: Option<String>,
    /// Client id.
    pub client_id: Option<String>,
    /// Created at.
    pub created_at: DateTime<Utc>,
    /// Updated at.
    pub updated_at: DateTime<Utc>,
}

/// A document the member accepted, as the data export lists it (ACC-140).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserConsent {
    /// Document.
    pub document: String,
    /// Version.
    pub version: String,
    /// Accepted at.
    pub accepted_at: DateTime<Utc>,
    /// Platform.
    pub platform: Option<String>,
    /// App version.
    pub app_version: Option<String>,
}

/// One active session of a member as the admin detail reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserSession {
    /// Id.
    pub id: String,
    /// Device name.
    pub device_name: Option<String>,
    /// Platform.
    pub platform: String,
    /// App version.
    pub app_version: Option<String>,
    /// Ip.
    pub ip: Option<String>,
    /// Last used at.
    pub last_used_at: DateTime<Utc>,
    /// Created at.
    pub created_at: DateTime<Utc>,
}

/// The OpenAPI shapes of the session payload and the device, shared by auth and users so one
/// component name has one type (ENG-592, `check:schema-names`).
pub mod schemas {
    use chrono::{DateTime, Utc};
    use serde::{Deserialize, Serialize};
    use utoipa::ToSchema;

    use super::AuthPayload;

    // The platform of a device.
    /// Device platform input.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, ToSchema)]
    pub enum DevicePlatformInput {
        /// Ios.
        #[serde(rename = "IOS")]
        Ios,
        /// Android.
        #[serde(rename = "ANDROID")]
        Android,
        /// Web.
        #[serde(rename = "WEB")]
        Web,
    }

    impl DevicePlatformInput {
        /// The persisted string.
        pub fn as_str(self) -> &'static str {
            match self {
                Self::Ios => "IOS",
                Self::Android => "ANDROID",
                Self::Web => "WEB",
            }
        }
    }

    // The device a session is opened on.
    /// Device input body.
    #[derive(Debug, Deserialize, ToSchema)]
    #[schema(as = DeviceInput)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct DeviceRequest {
        /// UUID generated and persisted by the client
        #[schema(format = Uuid)]
        pub device_id: String,
        /// Platform.
        #[schema(inline)]
        pub platform: DevicePlatformInput,
        /// Device name.
        #[schema(max_length = 120, nullable = false)]
        pub device_name: Option<String>,
        /// App version.
        #[schema(max_length = 32, nullable = false)]
        pub app_version: Option<String>,
    }

    // The member a session belongs to.
    /// Auth user body.
    #[derive(Debug, Serialize, ToSchema)]
    #[schema(as = AuthUser)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct AuthUserBody {
        /// Id.
        pub id: String,
        /// Email.
        #[schema(required = true)]
        pub email: Option<String>,
        /// Name.
        #[schema(required = true)]
        pub name: Option<String>,
        /// Status.
        pub status: String,
    }

    // A new or refreshed session.
    /// Auth payload body.
    #[derive(Debug, Serialize, ToSchema)]
    #[schema(as = AuthPayload)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    pub struct AuthPayloadBody {
        /// Access token.
        pub access_token: String,
        /// Refresh token.
        pub refresh_token: String,
        /// Access token expires at.
        pub access_token_expires_at: DateTime<Utc>,
        /// User.
        pub user: AuthUserBody,
        /// Is new user.
        pub is_new_user: bool,
        /// Needs consent.
        pub needs_consent: bool,
    }

    impl From<AuthPayload> for AuthPayloadBody {
        fn from(p: AuthPayload) -> Self {
            Self {
                access_token: p.access_token,
                refresh_token: p.refresh_token,
                access_token_expires_at: p.access_token_expires_at,
                user: AuthUserBody {
                    id: p.user.id,
                    email: p.user.email,
                    name: p.user.name,
                    status: p.user.status,
                },
                is_new_user: p.is_new_user,
                needs_consent: p.needs_consent,
            }
        }
    }
}
