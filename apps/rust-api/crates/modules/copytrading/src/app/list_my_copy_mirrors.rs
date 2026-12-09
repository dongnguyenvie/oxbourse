use oxb_kernel_core::AppError;
use oxb_kernel_core::paging::{self, Page, PageInput};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use super::UseCases;
use crate::infra::my_activity::{self, MirrorLine};

/// What `listMyCopyMirrors` returns: one mirrored copy of a lead fill.
pub type ListMyCopyMirrors = MirrorLine;

/// The keyset of a mirrors page (ENG-61).
#[derive(Serialize, Deserialize)]
struct MirrorCursor {
    id: i64,
}

impl UseCases {
    /// The copier's mirrored copies, newest first, of one portfolio or of all (CPY-23, CPY-41).
    ///
    /// # Errors
    /// `INVALID_CURSOR`, a database error.
    pub async fn list_my_copy_mirrors(
        &self,
        copier_id: Uuid,
        portfolio_id: Option<Uuid>,
        input: &PageInput,
    ) -> Result<Page<ListMyCopyMirrors>, AppError> {
        let after = input
            .after()
            .map(paging::decode::<MirrorCursor>)
            .transpose()?
            .map(|c| c.id);
        let rows = my_activity::list_mirrors(
            self.db.conn(),
            copier_id,
            portfolio_id,
            after,
            i64::try_from(input.fetch_limit()).unwrap_or(i64::MAX),
        )
        .await?;
        paging::build(rows, input, |m: &MirrorLine| MirrorCursor { id: m.id })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "test ticket OXB-9.11: unit: listMyCopyMirrors rules (CPY-41)"]
    fn list_my_copy_mirrors_rules() {}
}
