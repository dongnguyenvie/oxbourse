//! Adds the requester's account and the signed screenshot URL to requests (QA-13); the shared step
//! of submit, list, get and close.

use std::collections::HashMap;

use oxb_mod_users_port::support::SupportMember;

use super::UseCases;
use crate::domain::{ATTACHMENT_URL_TTL, Request};

/// A request with what the admin list adds to it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub request: Request,
    pub member: Option<SupportMember>,
    pub attachment_url: Option<String>,
}

impl UseCases {
    /// The account of a signed-in request; `None` when anonymous or on a read failure.
    pub(super) async fn member_of(&self, r: &Request) -> Option<SupportMember> {
        let id = r.user_id.as_ref()?;
        let mut found = self.members.members(std::slice::from_ref(id)).await.ok()?;
        found.remove(id)
    }

    pub(super) async fn row_of(&self, r: Request, member: Option<SupportMember>) -> Row {
        let mut attachment_url = None;
        if let Some(file_id) = &r.attachment_file_id
            && let Ok(Some(url)) = self.files.read_url(file_id, ATTACHMENT_URL_TTL).await
            && !url.is_empty()
        {
            attachment_url = Some(url);
        }
        Row {
            request: r,
            member,
            attachment_url,
        }
    }

    /// The accounts of signed-in requesters (one batch call) and the signed screenshot URLs.
    pub(super) async fn rows_of(&self, reqs: Vec<Request>) -> Vec<Row> {
        let ids: Vec<String> = reqs.iter().filter_map(|r| r.user_id.clone()).collect();
        let mut members: HashMap<String, SupportMember> = if ids.is_empty() {
            HashMap::new()
        } else {
            self.members.members(&ids).await.unwrap_or_default()
        };
        let mut out = Vec::with_capacity(reqs.len());
        for r in reqs {
            let m = r.user_id.as_ref().and_then(|u| members.get(u).cloned());
            out.push(self.row_of(r, m).await);
        }
        members.clear();
        out
    }

    /// One request as a [`Row`], 404 when unknown (the shared step of get and close).
    pub(super) async fn load_row(&self, id: &str) -> Result<Row, oxb_kernel_core::AppError> {
        if !oxb_kernel_core::ids::valid(id) {
            return Err(crate::domain::not_found());
        }
        let r = self
            .repo
            .find(self.db.conn(), id)
            .await?
            .ok_or_else(crate::domain::not_found)?;
        Ok(self.rows_of(vec![r]).await.remove(0))
    }
}
