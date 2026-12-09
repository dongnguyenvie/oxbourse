//! `oxb_mod_admin` reads members for the console search and detail (ENG-583): one slot per providing
//! module. The users module provides the directory and the account / member / sessions sections;
//! photos, moderation, chats and subscriptions provide the rest.

use std::sync::Arc;

use async_trait::async_trait;
use oxb_kernel_core::enums::MemberStatus;
use oxb_kernel_core::{AppError, Page};
use oxb_kernel_platform::Deps;
use oxb_mod_admin::app::{Consumers, DetailSection, UserDirectory, UserListItem, UserSearch};
use oxb_mod_chats::ChatsProvider;
use oxb_mod_moderation::{AdminSections, ReportsSectionProvider};
use oxb_mod_subscriptions::SubscriptionsProvider;
use oxb_mod_users::{AdminDirectoryProvider, AdminSearch, UsersModule};

/// The member directory of the console: the users [`AdminDirectoryProvider`].
pub struct AdminUsers {
    users: Arc<AdminDirectoryProvider>,
}

#[async_trait]
impl UserDirectory for AdminUsers {
    async fn search(&self, q: UserSearch) -> Result<Page<UserListItem>, AppError> {
        let page = self
            .users
            .search(AdminSearch {
                query: q.query,
                status: q.status,
                tier: q.tier,
                flagged: q.flagged,
                has_open_report: q.has_open_report,
                can_see_private: q.can_see_private,
                page: q.page,
            })
            .await?;
        Ok(Page {
            data: page
                .data
                .into_iter()
                .map(|r| UserListItem {
                    id: r.id,
                    email: r.email,
                    first_name: r.first_name,
                    status: serde_json::from_value(serde_json::Value::String(r.status))
                        .unwrap_or(MemberStatus::Active),
                    deleted: r.deleted,
                    created_at: r.created_at,
                    flagged: r.flagged,
                    has_open_report: r.has_open_report,
                })
                .collect(),
            page_info: page.page_info,
        })
    }

    async fn exists(&self, user_id: &str) -> Result<bool, AppError> {
        self.users.exists(user_id).await
    }
}

/// A users section of the detail, served by the users provider.
struct UsersSection {
    name: &'static str,
    users: Arc<AdminDirectoryProvider>,
}

#[async_trait]
impl DetailSection for UsersSection {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn load(
        &self,
        user_id: &str,
        can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        match self.name {
            "account" => self.users.account(user_id, can_see_private).await,
            "member" => self.users.member(user_id).await,
            _ => self.users.sessions(user_id, can_see_private).await,
        }
    }
}

/// The `sanctions` and `banList` sections, served by the moderation provider.
struct ModerationSection {
    name: &'static str,
    sections: Arc<AdminSections>,
}

#[async_trait]
impl DetailSection for ModerationSection {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn load(
        &self,
        user_id: &str,
        _can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        if self.name == "sanctions" {
            let rows = self.sections.sanctions(user_id).await?;
            return Ok(serde_json::Value::Array(
                rows.into_iter()
                    .map(|a| {
                        serde_json::json!({
                            "id": a.id,
                            "userId": a.user_id,
                            "type": a.r#type,
                            "reason": a.reason,
                            "note": a.note,
                            "expiresAt": a.expires_at,
                            "actorId": a.actor_id,
                            "reportId": a.report_id,
                            "acknowledgedAt": a.acknowledged_at,
                            "createdAt": a.created_at,
                        })
                    })
                    .collect(),
            ));
        }
        Ok(serde_json::json!({ "onBanList": self.sections.on_ban_list(user_id).await? }))
    }
}

/// The `reports` section: reports about the member, made by them, and their flags (RB-7.7).
struct ReportsSection(ReportsSectionProvider);

#[async_trait]
impl DetailSection for ReportsSection {
    fn name(&self) -> &'static str {
        "reports"
    }

    async fn load(
        &self,
        user_id: &str,
        _can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        self.0.load(user_id).await
    }
}

/// The "chat" section: the member's chat activity.
struct ChatSection(Arc<ChatsProvider>);

#[async_trait]
impl DetailSection for ChatSection {
    fn name(&self) -> &'static str {
        "chat"
    }

    async fn load(
        &self,
        user_id: &str,
        _can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        let s = self.0.stats(user_id).await?;
        Ok(serde_json::json!({
            "messagesSent": s.messages_sent,
            "openConversations": s.open_conversations,
            "closedConversations": s.closed_conversations,
        }))
    }
}

/// The `photos` section: the gallery with signed URLs, removed ones included.
struct PhotosSection(Arc<oxb_mod_photos::PhotosProvider>);

#[async_trait]
impl DetailSection for PhotosSection {
    fn name(&self) -> &'static str {
        "photos"
    }

    async fn load(
        &self,
        user_id: &str,
        _can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        let photos = self.0.admin_photos(user_id).await?;
        serde_json::to_value(photos).map_err(AppError::internal)
    }
}

/// The `subscription` section: plan, expiry and status.
struct SubscriptionSection(SubscriptionsProvider);

#[async_trait]
impl DetailSection for SubscriptionSection {
    fn name(&self) -> &'static str {
        "subscription"
    }

    async fn load(
        &self,
        user_id: &str,
        _can_see_private: bool,
    ) -> Result<serde_json::Value, AppError> {
        let s = self.0.admin_section(user_id).await?;
        serde_json::to_value(s).map_err(AppError::internal)
    }
}

/// The providers of `oxb_mod_admin`: one section per module that owns member data.
pub fn consumers(deps: &Deps) -> Consumers {
    // Builds the provider on its own users module: the constructors only wire structs.
    let users = UsersModule::new(deps, crate::modules::users_consumers(deps)).admin_directory();
    let own = |name| {
        Arc::new(UsersSection {
            name,
            users: users.clone(),
        }) as Arc<dyn DetailSection>
    };
    let sections = Arc::new(oxb_mod_moderation::admin_sections(
        deps,
        Arc::new(super::ModerationUsers::new(deps)),
    ));
    let moderation = |name| {
        Arc::new(ModerationSection {
            name,
            sections: sections.clone(),
        }) as Arc<dyn DetailSection>
    };
    Consumers {
        users: Arc::new(AdminUsers {
            users: users.clone(),
        }),
        sections: vec![
            own("account"),
            own("member"),
            own("sessions"),
            Arc::new(PhotosSection(super::UsersPhotos::new(deps).provider())),
            Arc::new(ReportsSection(oxb_mod_moderation::reports_section(
                deps,
                crate::modules::moderation_consumers(deps),
            ))),
            moderation("sanctions"),
            moderation("banList"),
            Arc::new(ChatSection(oxb_mod_chats::provider(deps))),
            Arc::new(SubscriptionSection(oxb_mod_subscriptions::provider(deps))),
        ],
    }
}
