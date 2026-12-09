//! What the use cases need from storage. The trait speaks `oxb_kernel_db::Conn` and `DbError`,
//! never a sqlx type, so it stays object safe and testable with a fake.

use async_trait::async_trait;
use oxb_kernel_db::{Conn, DbError};

use crate::domain::Asset;

#[async_trait]
pub trait Repository: Send + Sync {
    /// Every asset (enabled or not) with its networks, by code.
    async fn list_assets(&self, conn: Conn<'_>) -> Result<Vec<Asset>, DbError>;
}
