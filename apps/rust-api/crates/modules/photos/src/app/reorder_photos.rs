use std::collections::HashSet;

use oxb_kernel_core::AppError;

use super::{PhotoView, UseCases, photo_lock};
use crate::domain::errors::invalid_order;

/// What `reorderPhotos` takes: the complete ordered list of the member's photo ids.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReorderPhotosInput {
    pub ids: Vec<String>,
}

/// What `reorderPhotos` returns: the gallery in its new order.
pub type ReorderPhotos = Vec<PhotoView>;

impl UseCases {
    /// Sets the order of the gallery; the list must name every live photo once (PHO-8).
    pub async fn reorder_photos(
        &self,
        user_id: &str,
        input: ReorderPhotosInput,
    ) -> Result<ReorderPhotos, AppError> {
        let mut tx = self.db.begin().await?;
        let rows = match self.reorder_in(&mut tx, user_id, &input.ids).await {
            Ok(rows) => rows,
            Err(err) => {
                let _ = tx.rollback().await;
                return Err(err);
            }
        };
        tx.commit().await?;
        self.views(&rows).await
    }

    async fn reorder_in(
        &self,
        tx: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
        ids: &[String],
    ) -> Result<Vec<crate::domain::Photo>, AppError> {
        self.repo.lock(tx.conn(), &photo_lock(user_id)).await?;
        let current = self.repo.active_photos(tx.conn(), user_id).await?;
        let known: HashSet<&str> = current.iter().map(|p| p.id.as_str()).collect();
        if ids.len() != known.len() {
            return Err(invalid_order());
        }
        let mut seen = HashSet::with_capacity(ids.len());
        for id in ids {
            if !known.contains(id.as_str()) || !seen.insert(id.as_str()) {
                return Err(invalid_order());
            }
        }
        let now = self.clock.now();
        for (position, id) in ids.iter().enumerate() {
            self.repo
                .set_position(tx.conn(), id, position as i32, now)
                .await?;
        }
        Ok(self.repo.active_photos(tx.conn(), user_id).await?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::{Harness, new_id};

    #[tokio::test]
    async fn reorder_photos_rules() {
        let Some(h) = Harness::with_db() else { return };
        let me = h.visible_member();
        let (a, b, c) = (h.photo(&me, 0), h.photo(&me, 1), h.photo(&me, 2));
        let order = |ids: &[&str]| ReorderPhotosInput {
            ids: ids.iter().map(|s| (*s).to_owned()).collect(),
        };
        let bad = [
            order(&[&a.id, &b.id]),
            order(&[&a.id, &b.id, &c.id, &new_id()]),
            order(&[&a.id, &b.id, &new_id()]),
            order(&[&a.id, &a.id, &b.id]),
            order(&[]),
        ];
        for input in bad {
            let e = h.cases.reorder_photos(&me, input).await.unwrap_err();
            assert_eq!((e.status(), e.code()), (400, "INVALID_ORDER"));
        }
        assert_eq!(
            h.positions(&me),
            vec![(a.id.clone(), 0), (b.id.clone(), 1), (c.id.clone(), 2)]
        );
        // another member's photo is unknown to this gallery
        let other = h.photo(&h.visible_member(), 0);
        let e = h
            .cases
            .reorder_photos(&me, order(&[&a.id, &b.id, &other.id]))
            .await
            .unwrap_err();
        assert_eq!(e.code(), "INVALID_ORDER");

        let rows = h
            .cases
            .reorder_photos(&me, order(&[&c.id, &a.id, &b.id]))
            .await
            .unwrap();
        let got: Vec<(&str, i32)> = rows.iter().map(|p| (p.id.as_str(), p.position)).collect();
        assert_eq!(got, vec![(&*c.id, 0), (&*a.id, 1), (&*b.id, 2)]);
    }
}
