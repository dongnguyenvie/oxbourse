use oxb_kernel_core::AppError;

use super::UseCases;
use super::exports::DataExport;

impl UseCases {
    /// ACC-145: the member's latest export, or `None`.
    pub async fn my_data_export(&self, user_id: &str) -> Result<Option<DataExport>, AppError> {
        Ok(self
            .exports_repo
            .latest_export(self.db.conn(), user_id)
            .await?)
    }
}
