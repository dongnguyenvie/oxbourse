use oxb_kernel_core::AppError;
use oxb_kernel_core::enums::MemberStatus;

use super::{MemberRow, UseCases};
use crate::domain::not_found;

impl UseCases {
    /// ACC-193: one member by id, as the directory shows them; NOT_FOUND for a member that is not
    /// ACTIVE or is in a block with the viewer.
    pub async fn member(&self, viewer_id: &str, member_id: &str) -> Result<MemberRow, AppError> {
        let m = match self.repo.find_user(self.db.conn(), member_id).await? {
            Some(m) if m.status == MemberStatus::Active.as_str() => m,
            _ => return Err(not_found()),
        };
        let blocked = self.consumers.blocks.blocked_ids(viewer_id).await?;
        if blocked.iter().any(|id| id == member_id) {
            return Err(not_found());
        }
        let mut rows = self.directory_rows(vec![m]).await;
        rows.pop().ok_or_else(not_found)
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::*;
    #[tokio::test]
    async fn member_rules() {
        let h = Harness::with_user("m1");
        h.photos
            .0
            .lock()
            .unwrap()
            .insert("m1".into(), "https://img/1".into());
        let row = h.cases.member("viewer", "m1").await.unwrap();
        assert_eq!((row.id.as_str(), row.name.as_str()), ("m1", "Lan"));
        assert_eq!(row.photo_url.as_deref(), Some("https://img/1"));
        for status in ["SUSPENDED", "BANNED", "DELETED", "ONBOARDING"] {
            let mut u = user(&format!("s-{status}"));
            u.status = status.into();
            h.repo.put(u);
            let e = h
                .cases
                .member("viewer", &format!("s-{status}"))
                .await
                .unwrap_err();
            assert_eq!(e.status(), 404, "{status}");
        }
        h.blocks.0.lock().unwrap().push("m1".into());
        assert_eq!(
            h.cases.member("viewer", "m1").await.unwrap_err().status(),
            404
        );
        assert_eq!(
            h.cases.member("viewer", "nope").await.unwrap_err().status(),
            404
        );
    }
}
