//! Appeals as the admin queue shows them (MOD-84): one batch per read for the whole page, whatever
//! its size.

use std::collections::HashMap;

use chrono::{DateTime, Utc};
use oxb_kernel_core::AppError;

use super::UseCases;
use crate::domain::{APPEAL_REPORTS_SHOWN, Appeal, ReportSummary};

/// The original sanction of an appeal.
#[derive(Debug, Clone, PartialEq)]
pub struct AppealAction {
    pub id: String,
    pub r#type: String,
    pub reason: String,
    pub note: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub actor_id: Option<String>,
    pub actor_name: Option<String>,
    pub report_id: Option<String>,
    pub ban_entries: i64,
    pub created_at: DateTime<Utc>,
}

/// An appeal in the admin queue.
#[derive(Debug, Clone, PartialEq)]
pub struct AppealItem {
    pub id: String,
    pub status: String,
    pub message: String,
    pub locale: String,
    pub user_id: String,
    pub user_name: Option<String>,
    pub user_status: Option<String>,
    pub action: AppealAction,
    pub reports: Vec<ReportSummary>,
    pub note: Option<String>,
    pub decided_by: Option<String>,
    pub decided_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl UseCases {
    pub(super) async fn appeal_items(&self, rows: &[Appeal]) -> Result<Vec<AppealItem>, AppError> {
        if rows.is_empty() {
            return Ok(Vec::new());
        }
        let user_ids: Vec<String> = rows.iter().map(|a| a.user_id.clone()).collect();
        let action_ids: Vec<String> = rows.iter().map(|a| a.action_id.clone()).collect();
        let states = self.consumers.accounts.states(&user_ids).await?;
        let actions: HashMap<String, _> = self
            .repo
            .actions_by_id(self.db.conn(), &action_ids)
            .await?
            .into_iter()
            .map(|a| (a.id.clone(), a))
            .collect();
        let actors: Vec<String> = actions
            .values()
            .filter_map(|a| a.actor_id.clone())
            .collect();
        let names = if actors.is_empty() {
            HashMap::new()
        } else {
            self.consumers.staff.emails(&actors).await?
        };
        let counts = self
            .repo
            .count_ban_entries_of_actions(self.db.conn(), &action_ids)
            .await?;
        let mut reports: HashMap<String, Vec<ReportSummary>> = HashMap::new();
        for r in self
            .consumers
            .reports
            .reports_about(&user_ids, APPEAL_REPORTS_SHOWN)
            .await?
        {
            reports.entry(r.reported_id.clone()).or_default().push(r);
        }
        let mut out = Vec::with_capacity(rows.len());
        for a in rows {
            let Some(action) = actions.get(&a.action_id) else {
                continue;
            };
            let st = states.get(&a.user_id);
            out.push(AppealItem {
                id: a.id.clone(),
                status: a.status.clone(),
                message: a.message.clone(),
                locale: a.locale.clone(),
                user_id: a.user_id.clone(),
                user_name: st.and_then(|s| s.name.clone()),
                user_status: st.map(|s| s.status.clone()),
                action: AppealAction {
                    id: action.id.clone(),
                    r#type: action.r#type.clone(),
                    reason: action.reason.clone(),
                    note: action.note.clone(),
                    expires_at: action.expires_at,
                    actor_id: action.actor_id.clone(),
                    actor_name: action.actor_id.as_ref().and_then(|i| names.get(i)).cloned(),
                    report_id: action.report_id.clone(),
                    ban_entries: counts.get(&action.id).copied().unwrap_or(0),
                    created_at: action.created_at,
                },
                reports: reports.get(&a.user_id).cloned().unwrap_or_default(),
                note: a.note.clone(),
                decided_by: a.decided_by_id.clone(),
                decided_at: a.decided_at,
                created_at: a.created_at,
            });
        }
        Ok(out)
    }
}
