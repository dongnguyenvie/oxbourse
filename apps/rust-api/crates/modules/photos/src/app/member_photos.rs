use oxb_kernel_core::AppError;

use super::{PhotoView, UseCases};
use crate::domain::errors::not_found;

/// What `memberPhotos` returns: another member's gallery in order.
pub type MemberPhotos = Vec<PhotoView>;

impl UseCases {
    /// A member's gallery; NOT_FOUND when the member is hidden or in a block with the viewer
    /// (PHO-9).
    pub async fn member_photos(
        &self,
        viewer_id: &str,
        member_id: &str,
    ) -> Result<MemberPhotos, AppError> {
        if viewer_id != member_id {
            if !self.consumers.members.visible(member_id).await? {
                return Err(not_found());
            }
            if self
                .consumers
                .blocks
                .is_blocked(viewer_id, member_id)
                .await?
            {
                return Err(not_found());
            }
        }
        let rows = self.repo.active_photos(self.db.conn(), member_id).await?;
        self.views(&rows).await
    }
}

#[cfg(test)]
mod tests {
    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn member_photos_rules() {
        let Some(h) = Harness::with_db() else { return };
        let viewer = h.visible_member();
        let member = h.visible_member();
        let p = h.photo(&member, 0);
        let rows = h.cases.member_photos(&viewer, &member).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, p.id);
        assert!(rows[0].url.contains(&p.storage_key));

        // a hidden member (not visible) and an unknown one are NOT_FOUND
        for hidden in [new_id(), "not-a-uuid".to_owned()] {
            let e = h.cases.member_photos(&viewer, &hidden).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (404, "NOT_FOUND"), "{hidden}");
        }
        h.members.0.lock().unwrap().remove(&member);
        let e = h.cases.member_photos(&viewer, &member).await.unwrap_err();
        assert_eq!(e.status(), 404);
        h.members.0.lock().unwrap().insert(member.clone());

        // a block either way
        h.blocks
            .0
            .lock()
            .unwrap()
            .insert((member.clone(), viewer.clone()));
        let e = h.cases.member_photos(&viewer, &member).await.unwrap_err();
        assert_eq!(e.status(), 404);

        // the own gallery needs neither visibility nor a clean block record
        h.members.0.lock().unwrap().clear();
        assert_eq!(
            h.cases.member_photos(&member, &member).await.unwrap().len(),
            1
        );
    }
}
