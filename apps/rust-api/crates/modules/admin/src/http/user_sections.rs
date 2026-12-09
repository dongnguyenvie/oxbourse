//! The contract of the `sections` of `adminUser`: one typed entry per providing module. The
//! providers answer JSON of these shapes through `DetailSection`; these types describe it. `Action`
//! and `ReportsSectionData` belong to moderation and are only referenced by name here (moderation
//! adds them to the contract).

use chrono::{DateTime, Utc};
use serde::Serialize;
use utoipa::ToSchema;
use utoipa::openapi::schema::{ArrayBuilder, SchemaType, Type};
use utoipa::openapi::{Ref, RefOr, Schema};

fn ref_to(name: &str) -> RefOr<Schema> {
    RefOr::Ref(Ref::from_schema_name(name))
}

fn actions() -> RefOr<Schema> {
    RefOr::T(Schema::Array(
        ArrayBuilder::new()
            .items(ref_to("Action"))
            .schema_type(SchemaType::from_iter([Type::Array, Type::Null]))
            .build(),
    ))
}

fn reports_ref() -> RefOr<Schema> {
    ref_to("ReportsSectionData")
}

// A way the member signs in.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminSignInMethod)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SignInMethodSection {
    provider: String,
    #[schema(required = true)]
    email: Option<String>,
    created_at: DateTime<Utc>,
}

// The account of the member.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminAccountInfo)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountSection {
    status: String,
    #[schema(required = true)]
    suspended_until: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
    #[schema(required = true)]
    last_active_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    deleted_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    purge_after: Option<DateTime<Utc>>,
    #[schema(required = true)]
    email: Option<String>,
    #[schema(nullable = true)]
    sign_in_methods: Vec<SignInMethodSection>,
}

// The member profile.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminMemberInfo)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MemberSection {
    #[schema(required = true)]
    first_name: Option<String>,
    #[schema(required = true)]
    locale: Option<String>,
    paused: bool,
}

// A session of the member.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminSessionInfo)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionSection {
    id: String,
    #[schema(required = true)]
    device_name: Option<String>,
    platform: String,
    #[schema(required = true)]
    app_version: Option<String>,
    #[schema(required = true)]
    ip: Option<String>,
    last_used_at: DateTime<Utc>,
    created_at: DateTime<Utc>,
}

// A photo of the member.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminPhoto)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PhotoSection {
    id: String,
    #[schema(format = Int64)]
    position: i64,
    /// Short-lived signed URL; null once removed or when signing failed
    #[schema(required = true)]
    url: Option<String>,
    #[schema(required = true)]
    deleted_at: Option<DateTime<Utc>>,
    created_at: DateTime<Utc>,
}

// The ban list block.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = OnBanListSection)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BanListSection {
    /// The member's email, phone or sign-in subject is on the ban list
    on_ban_list: bool,
}

// The chat activity block.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = ChatStats)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ChatSection {
    #[schema(format = Int64)]
    messages_sent: i64,
    #[schema(format = Int64)]
    open_conversations: i64,
    #[schema(format = Int64)]
    closed_conversations: i64,
}

// The subscription block.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminSubscription)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SubscriptionSection {
    tier: String,
    #[schema(required = true)]
    expires_at: Option<DateTime<Utc>>,
    #[schema(required = true)]
    status: Option<String>,
}

// The member detail by section.
#[derive(Debug, Serialize, ToSchema)]
#[schema(as = AdminUserSections)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UserSections {
    account: AccountSection,
    member: MemberSection,
    #[schema(nullable = true)]
    sessions: Vec<SessionSection>,
    #[schema(nullable = true)]
    photos: Vec<PhotoSection>,
    #[schema(schema_with = actions)]
    sanctions: Vec<()>,
    #[schema(schema_with = reports_ref)]
    reports: (),
    ban_list: BanListSection,
    chat: ChatSection,
    subscription: SubscriptionSection,
}
