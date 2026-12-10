//! `oxb_mod_admin_port`: what other modules may use of the admin module (ENG-583): the staff
//! action they hand to the audit log. The role table and the permission check live in
//! `oxb_mod_admin` and are reached through `Guards::require_permission` (ENG-71).

#![deny(missing_docs)]

/// Audit action of a refused staff call.
pub const ACTION_PERMISSION_DENIED: &str = "permission_denied";
/// Audit entity type of staff accounts.
pub const ENTITY_ADMIN_ACCOUNT: &str = "AdminAccount";

/// A staff action for `oxb_mod_admin`'s `AuditProvider` to record in the audit log: support close,
/// campaigns, moderation. The actor is the signed-in staff account.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StaffAction {
    /// The staff account that acted (uuid text).
    pub actor_id: String,
    /// An action value such as `user.ban`.
    pub action: String,
    /// Entity type.
    pub entity_type: String,
    /// Entity id.
    pub entity_id: Option<String>,
    /// The member the action is about (uuid text), when there is one.
    pub target_user_id: Option<String>,
    /// Before.
    pub before: Option<serde_json::Value>,
    /// After.
    pub after: Option<serde_json::Value>,
    /// Request id.
    pub request_id: Option<String>,
    /// Raw; hashed before it is stored.
    pub ip: Option<String>,
    /// Raw; hashed before it is stored.
    pub user_agent: Option<String>,
}
