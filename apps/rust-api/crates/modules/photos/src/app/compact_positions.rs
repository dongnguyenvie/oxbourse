use oxb_kernel_core::AppError;
use oxb_kernel_db::Conn;

use super::UseCases;

impl UseCases {
    /// Renumbers the member's live photos 0..n-1 without gaps (PHO-7), inside the caller's
    /// transaction.
    pub(crate) async fn compact_positions(
        &self,
        conn: &mut oxb_kernel_db::Tx<'_>,
        user_id: &str,
    ) -> Result<(), AppError> {
        let rows = self.repo.active_photos(conn.conn(), user_id).await?;
        let now = self.clock.now();
        for (position, row) in rows.iter().enumerate() {
            let position = position as i32;
            if row.position != position {
                let c: Conn<'_> = conn.conn();
                self.repo.set_position(c, &row.id, position, now).await?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::app::Repository;
    use crate::app::testing::{Harness, new_id};

    /// The gaps a deleted photo leaves close (Postgres).
    #[tokio::test]
    async fn compact_positions_rules() {
        let Some(h) = Harness::pg() else { return };
        let me = new_id();
        let at = *h.clock.0.lock().unwrap();
        let mut ids = Vec::new();
        for (i, pos) in [0, 2, 5].into_iter().enumerate() {
            let id = new_id();
            let p = crate::domain::Photo {
                id: id.clone(),
                user_id: me.clone(),
                file_id: new_id(),
                storage_key: format!("k/{i}"),
                bucket: "b".into(),
                position: pos,
                width: 640,
                height: 480,
                content_type: "image/jpeg".into(),
                size_bytes: 1,
                created_at: at,
                updated_at: at,
                deleted_at: None,
            };
            crate::infra::PgPhotos
                .create_photo(h.db.conn(), &p)
                .await
                .unwrap();
            ids.push(id);
        }
        let mut tx = h.db.begin().await.unwrap();
        h.cases.compact_positions(&mut tx, &me).await.unwrap();
        tx.commit().await.unwrap();
        let got = h.cases.my_photos(&me).await.unwrap();
        assert_eq!(
            got.iter()
                .map(|p| (p.id.clone(), p.position))
                .collect::<Vec<_>>(),
            vec![
                (ids[0].clone(), 0),
                (ids[1].clone(), 1),
                (ids[2].clone(), 2)
            ]
        );
    }
}
